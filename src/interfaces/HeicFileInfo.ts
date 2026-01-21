import { ConversionStatus } from "./ConversionStatus";

export interface HeicFileInfo {
  full_path: string,
  name: string,
  size_bytes: number,
  resolution: [number, number],
  status: ConversionStatus
}