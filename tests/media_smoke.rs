use heic_nope::conversion::convert_media_task;
use heic_nope::ffmpeg::ToolPaths;
use heic_nope::media::get_media_file_infos;
use heic_nope::types::{ConversionBundle, ConversionPair};
use libheif_rs::{Channel, ColorSpace, CompressionFormat, HeifContext, Image, LibHeif, RgbChroma};
use std::process::Command;

/// Exercises the real native libraries and bundled tools without a desktop session.
#[test]
fn mixed_batch_probes_converts_and_repeats_after_failure() {
    #[cfg(windows)]
    heic_nope::media::configure_heif_plugins();
    let temporary = tempfile::tempdir().unwrap();
    let input = temporary.path().join("photo.HEIC");
    let output = temporary.path().join("photo.jpg");
    let mov = temporary.path().join("video.MOV");
    let mp4 = temporary.path().join("video.mp4");
    let bad = temporary.path().join("broken.heif");
    let tools = ToolPaths::discover();

    let libheif = LibHeif::new();
    let mut image = Image::new(32, 24, ColorSpace::Rgb(RgbChroma::Rgb)).unwrap();
    image
        .create_plane(Channel::Interleaved, 32, 24, 24)
        .unwrap();
    image.planes_mut().interleaved.unwrap().data.fill(128);
    let mut encoder = libheif.encoder_for_format(CompressionFormat::Hevc).unwrap();
    let mut context = HeifContext::new().unwrap();
    let handle = context.encode_image(&image, &mut encoder, None).unwrap();
    let xmp = b"<x:xmpmeta xmlns:x='adobe:ns:meta/'/>";
    context.add_xmp_metadata(&handle, xmp).unwrap();
    context.write_to_file(input.to_str().unwrap()).unwrap();
    std::fs::write(&bad, b"invalid media").unwrap();

    // A JPEG source avoids reliance on FFmpeg's optional lavfi input device.
    image::RgbImage::from_pixel(32, 24, image::Rgb([128, 128, 128]))
        .save(&output)
        .unwrap();
    let generated = Command::new(&tools.ffmpeg)
        .args(["-y", "-i"])
        .arg(&output)
        .args(["-frames:v", "1", "-c:v", "mpeg4"])
        .arg(&mov)
        .output()
        .unwrap();
    assert!(
        generated.status.success(),
        "{}",
        String::from_utf8_lossy(&generated.stderr)
    );

    let paths = [&input, &mov, &bad]
        .map(|path| path.to_string_lossy().into_owned())
        .to_vec();
    let infos = get_media_file_infos(paths, &tools.ffprobe);
    assert_eq!(infos.len(), 3);
    assert_eq!(infos[0].resolution, (32, 24));
    assert_eq!(infos[1].resolution, (32, 24));
    assert!(infos[1].duration_secs.is_some_and(|secs| secs > 0.0));
    assert_eq!(infos[2].resolution, (0, 0));
    for info in &infos[..2] {
        let preview = heic_nope::media::thumbnail(info, &tools.ffmpeg).expect("missing thumbnail");
        assert!(preview.width() <= 96 && preview.height() <= 96);
        assert_eq!(preview.width(), preview.height());
    }
    assert!(heic_nope::media::thumbnail(&infos[2], &tools.ffmpeg).is_none());
    for _ in 0..2 {
        let pairs = [
            (&input, &output),
            (&mov, &mp4),
            (&bad, &temporary.path().join("bad.jpg")),
        ]
        .map(|(input, output)| ConversionPair {
            input_path: input.to_string_lossy().into_owned(),
            output_path: output.to_string_lossy().into_owned(),
        })
        .to_vec();
        let summary = convert_media_task(
            ConversionBundle {
                file_names: pairs,
                quality: 75,
                n_jobs: 2,
            },
            &tools,
            |_| {},
        );
        assert_eq!(
            (summary.total, summary.succeeded, summary.errors.len()),
            (3, 2, 1)
        );
        let jpeg = image::open(&output).unwrap();
        assert_eq!((jpeg.width(), jpeg.height()), (32, 24));
        let bytes = std::fs::read(&output).unwrap();
        assert!(bytes.windows(xmp.len()).any(|window| window == xmp));
        assert!(std::fs::metadata(&mp4).unwrap().len() > 0);
    }
}
