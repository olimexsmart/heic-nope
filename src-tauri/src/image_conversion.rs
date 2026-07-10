use crate::types::{ConversionPair, DynError};
use image::{
    codecs::jpeg::JpegEncoder,
    ExtendedColorType,
    ImageEncoder,
};
use libheif_rs::{ColorSpace, HeifContext, ImageHandle, ItemId, LibHeif, RgbChroma};
use std::{
    fs::File,
    io::{self, BufWriter, Write},
};

// This module handles the HEIC -> JPEG path and keeps metadata handling
// close to the decode/encode logic.
pub(crate) fn convert_heic_to_jpeg(
    pair: &ConversionPair,
    quality: u8,
) -> Result<(), DynError> {
    if !(1..=100).contains(&quality) {
        return Err(invalid_input(format!(
            "JPEG quality must be between 1 and 100, got {quality}"
        ))
        .into());
    }

    let ctx = HeifContext::read_from_file(&pair.input_path)?;
    let handle = ctx.primary_image_handle()?;

    // Extract metadata before encoding so the JPEG can preserve it.
    let exif = extract_exif_tiff(&handle)?;
    let icc = handle.color_profile_raw().map(|profile| profile.data);
    let xmp = extract_xmp(&handle);

    let lib_heif = LibHeif::new();

    // The default decoding behavior applies HEIF transformations such as
    // rotation, mirroring and cropping.
    let image = lib_heif.decode(&handle, ColorSpace::Rgb(RgbChroma::Rgb), None)?;

    let planes = image.planes();
    let interleaved = planes.interleaved.as_ref().ok_or_else(|| {
        invalid_data("Decoded HEIC image has no interleaved RGB plane")
    })?;

    let width = interleaved.width;
    let height = interleaved.height;

    // JPEG dimensions are encoded with 16-bit fields.
    if width == 0 || height == 0 || width > u16::MAX as u32 || height > u16::MAX as u32 {
        return Err(invalid_data(format!(
            "Unsupported JPEG dimensions: {width}x{height}"
        ))
        .into());
    }

    // libheif may return padded rows; JPEG needs tightly packed RGB bytes.
    let rgb = pack_rgb_rows(interleaved.data, width, height, interleaved.stride)?;

    // Encode in memory so XMP can be inserted before writing the file.
    let mut jpeg = Vec::new();

    {
        let mut encoder = JpegEncoder::new_with_quality(&mut jpeg, quality);

        if let Some(exif) = exif {
            encoder.set_exif_metadata(exif)?;
        }

        if let Some(icc) = icc {
            encoder.set_icc_profile(icc)?;
        }

        encoder.encode(&rgb, width, height, ExtendedColorType::Rgb8)?;
    }

    if let Some(xmp) = xmp {
        insert_standard_xmp(&mut jpeg, &xmp)?;
    }

    let file = File::create(&pair.output_path)?;
    let mut writer = BufWriter::new(file);
    writer.write_all(&jpeg)?;
    writer.flush()?;

    Ok(())
}

fn pack_rgb_rows(
    data: &[u8],
    width: u32,
    height: u32,
    stride: usize,
) -> io::Result<Vec<u8>> {
    // Convert the decoded dimensions to host-sized integers first.
    let width = usize::try_from(width)
        .map_err(|_| invalid_data("Image width does not fit usize"))?;
    let height = usize::try_from(height)
        .map_err(|_| invalid_data("Image height does not fit usize"))?;

    let row_bytes = width
        .checked_mul(3)
        .ok_or_else(|| invalid_data("RGB row size overflow"))?;

    if stride < row_bytes {
        return Err(invalid_data(format!(
            "Invalid RGB stride: row requires {row_bytes} bytes, stride is {stride}"
        )));
    }

    // Pre-size the output buffer to the exact packed pixel size.
    let packed_size = row_bytes
        .checked_mul(height)
        .ok_or_else(|| invalid_data("RGB image size overflow"))?;

    // The final row may omit trailing padding, so only require its real
    // pixel bytes rather than a full padded row.
    let required_source_size = if height == 0 {
        0
    } else {
        stride
            .checked_mul(height - 1)
            .and_then(|offset| offset.checked_add(row_bytes))
            .ok_or_else(|| invalid_data("RGB source size overflow"))?
    };

    if data.len() < required_source_size {
        return Err(invalid_data(format!(
            "Truncated RGB plane: need at least {required_source_size} bytes, got {}",
            data.len()
        )));
    }

    let mut packed = Vec::with_capacity(packed_size);

    for y in 0..height {
        let start = y
            .checked_mul(stride)
            .ok_or_else(|| invalid_data("RGB row offset overflow"))?;
        let end = start
            .checked_add(row_bytes)
            .ok_or_else(|| invalid_data("RGB row end overflow"))?;

        packed.extend_from_slice(&data[start..end]);
    }

    Ok(packed)
}

fn extract_exif_tiff(handle: &ImageHandle) -> Result<Option<Vec<u8>>, DynError> {
    // HEIF stores EXIF as metadata blocks; some images have none.
    let block_count = handle.number_of_metadata_blocks(b"Exif");

    if block_count <= 0 {
        return Ok(None);
    }

    let mut ids: Vec<ItemId> = vec![0; block_count as usize];
    let written = handle.metadata_block_ids(&mut ids, b"Exif");
    ids.truncate(written);

    let Some(metadata_id) = ids.first().copied() else {
        return Ok(None);
    };

    let raw = handle.metadata(metadata_id)?;

    if raw.len() < 4 {
        return Err(invalid_data(
            "HEIF EXIF block is shorter than its four-byte offset field",
        )
        .into());
    }

    let offset = u32::from_be_bytes(
        raw[0..4]
            .try_into()
            .map_err(|_| invalid_data("Invalid HEIF EXIF offset"))?,
    );

    // The TIFF payload starts after the 4-byte EXIF offset field.
    let tiff_start = 4usize
        .checked_add(
            usize::try_from(offset)
                .map_err(|_| invalid_data("EXIF offset does not fit usize"))?,
        )
        .ok_or_else(|| invalid_data("EXIF offset overflow"))?;

    let mut tiff = raw
        .get(tiff_start..)
        .ok_or_else(|| {
            invalid_data(format!(
                "EXIF TIFF offset {tiff_start} exceeds block size {}",
                raw.len()
            ))
        })?
        .to_vec();

    if !tiff.starts_with(b"II\x2A\x00") && !tiff.starts_with(b"MM\x00\x2A") {
        return Err(invalid_data(
            "HEIF EXIF block does not contain a valid TIFF header",
        )
        .into());
    }

    // JPEG APP1 can hold at most 65,533 payload bytes. Six bytes are
    // consumed by the "Exif\0\0" identifier added by JpegEncoder.
    const MAX_EXIF_TIFF_SIZE: usize = 65_533 - 6;

    if tiff.len() > MAX_EXIF_TIFF_SIZE {
        return Err(invalid_data(format!(
            "EXIF data is too large for one JPEG APP1 segment: {} bytes",
            tiff.len()
        ))
        .into());
    }

    // libheif already applied geometric transforms, so reset EXIF
    // orientation to prevent a second rotation in JPEG viewers.
    normalize_exif_orientation(&mut tiff)?;

    Ok(Some(tiff))
}

#[derive(Clone, Copy)]
enum TiffEndian {
    Little,
    Big,
}

fn normalize_exif_orientation(tiff: &mut [u8]) -> io::Result<()> {
    if tiff.len() < 8 {
        return Err(invalid_data("Truncated TIFF header"));
    }

    // TIFF can be little-endian ("II") or big-endian ("MM").
    let endian = match &tiff[0..2] {
        b"II" => TiffEndian::Little,
        b"MM" => TiffEndian::Big,
        _ => return Err(invalid_data("Invalid TIFF byte order")),
    };

    if read_u16(tiff, 2, endian)? != 42 {
        return Err(invalid_data("Invalid TIFF magic value"));
    }

    let ifd0_offset = usize::try_from(read_u32(tiff, 4, endian)?)
        .map_err(|_| invalid_data("IFD0 offset does not fit usize"))?;

    let entry_count = usize::from(read_u16(tiff, ifd0_offset, endian)?);
    let entries_start = ifd0_offset
        .checked_add(2)
        .ok_or_else(|| invalid_data("IFD0 entry offset overflow"))?;

    let entries_size = entry_count
        .checked_mul(12)
        .ok_or_else(|| invalid_data("IFD0 size overflow"))?;

    let entries_end = entries_start
        .checked_add(entries_size)
        .ok_or_else(|| invalid_data("IFD0 end overflow"))?;

    if entries_end > tiff.len() {
        return Err(invalid_data("Truncated IFD0 directory"));
    }

    const ORIENTATION_TAG: u16 = 0x0112;
    const TIFF_TYPE_SHORT: u16 = 3;

    // Walk the first image directory and rewrite the orientation tag
    // to "normal" if it is a single SHORT value.
    for index in 0..entry_count {
        let entry = entries_start + index * 12;

        let tag = read_u16(tiff, entry, endian)?;
        if tag != ORIENTATION_TAG {
            continue;
        }

        let field_type = read_u16(tiff, entry + 2, endian)?;
        let value_count = read_u32(tiff, entry + 4, endian)?;

        if field_type == TIFF_TYPE_SHORT && value_count == 1 {
            write_u16(tiff, entry + 8, endian, 1)?;
        }

        break;
    }

    Ok(())
}

fn read_u16(bytes: &[u8], offset: usize, endian: TiffEndian) -> io::Result<u16> {
    let value = bytes
        .get(offset..offset + 2)
        .ok_or_else(|| invalid_data("Truncated TIFF u16 value"))?;

    Ok(match endian {
        TiffEndian::Little => u16::from_le_bytes([value[0], value[1]]),
        TiffEndian::Big => u16::from_be_bytes([value[0], value[1]]),
    })
}

fn read_u32(bytes: &[u8], offset: usize, endian: TiffEndian) -> io::Result<u32> {
    let value = bytes
        .get(offset..offset + 4)
        .ok_or_else(|| invalid_data("Truncated TIFF u32 value"))?;

    Ok(match endian {
        TiffEndian::Little => {
            u32::from_le_bytes([value[0], value[1], value[2], value[3]])
        }
        TiffEndian::Big => u32::from_be_bytes([value[0], value[1], value[2], value[3]]),
    })
}

fn write_u16(
    bytes: &mut [u8],
    offset: usize,
    endian: TiffEndian,
    value: u16,
) -> io::Result<()> {
    let destination = bytes
        .get_mut(offset..offset + 2)
        .ok_or_else(|| invalid_data("Truncated TIFF u16 destination"))?;

    let encoded = match endian {
        TiffEndian::Little => value.to_le_bytes(),
        TiffEndian::Big => value.to_be_bytes(),
    };

    destination.copy_from_slice(&encoded);
    Ok(())
}

fn extract_xmp(handle: &ImageHandle) -> Option<Vec<u8>> {
    // Prefer the standard RDF/XMP payload when it is present.
    handle
        .all_metadata()
        .into_iter()
        .find(|metadata| metadata.content_type == "application/rdf+xml")
        .map(|metadata| metadata.raw_data)
}

fn insert_standard_xmp(jpeg: &mut Vec<u8>, xmp: &[u8]) -> io::Result<()> {
    const XMP_IDENTIFIER: &[u8] = b"http://ns.adobe.com/xap/1.0/\0";

    if !jpeg.starts_with(&[0xFF, 0xD8]) {
        return Err(invalid_data("Encoded data is not a JPEG"));
    }

    let payload_size = XMP_IDENTIFIER
        .len()
        .checked_add(xmp.len())
        .ok_or_else(|| invalid_data("XMP segment size overflow"))?;

    // Segment length includes its own two-byte length field but not
    // the FF E1 marker.
    let segment_length = payload_size
        .checked_add(2)
        .ok_or_else(|| invalid_data("XMP segment length overflow"))?;

    if segment_length > u16::MAX as usize {
        return Err(invalid_data(
            "XMP data requires Adobe Extended XMP, which is not implemented",
        ));
    }

    let mut segment = Vec::with_capacity(payload_size + 4);
    segment.extend_from_slice(&[0xFF, 0xE1]);
    segment.extend_from_slice(&(segment_length as u16).to_be_bytes());
    segment.extend_from_slice(XMP_IDENTIFIER);
    segment.extend_from_slice(xmp);

    // Insert the APP1 segment before the first non-metadata JPEG marker.
    let insertion_point = end_of_leading_jpeg_metadata(jpeg)?;
    jpeg.splice(insertion_point..insertion_point, segment);

    Ok(())
}

fn end_of_leading_jpeg_metadata(jpeg: &[u8]) -> io::Result<usize> {
    let mut position = 2;

    // Skip over APP and comment segments at the start of the JPEG stream.
    while position + 4 <= jpeg.len() && jpeg[position] == 0xFF {
        let marker = jpeg[position + 1];

        let is_application_segment = (0xE0..=0xEF).contains(&marker);
        let is_comment_segment = marker == 0xFE;

        if !is_application_segment && !is_comment_segment {
            break;
        }

        let length = u16::from_be_bytes([jpeg[position + 2], jpeg[position + 3]]) as usize;

        if length < 2 {
            return Err(invalid_data("Invalid JPEG segment length"));
        }

        position = position
            .checked_add(2 + length)
            .ok_or_else(|| invalid_data("JPEG segment offset overflow"))?;

        if position > jpeg.len() {
            return Err(invalid_data("Truncated JPEG metadata segment"));
        }
    }

    Ok(position)
}

fn invalid_data(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

fn invalid_input(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message.into())
}
