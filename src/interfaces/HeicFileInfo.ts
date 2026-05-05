export type MediaKind = "heic" | "mov" | "unknown";

export interface MediaFileInfo {
  full_path: string,
  name: string,
  size_bytes: number,
  resolution: [number, number],
  media_kind: MediaKind
}

export type HeicFileInfo = MediaFileInfo;
