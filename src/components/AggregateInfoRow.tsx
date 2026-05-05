import { MediaFileInfo } from "../interfaces/HeicFileInfo"
import { ByteFormatter } from "./ByteFormatter"


export const AggregateInfoRow = ({ fileInfos, className }: { fileInfos: MediaFileInfo[], className: string }) => {
  if(fileInfos.length === 0) return (<div></div>)

  let allBytes = fileInfos.reduce((acc, o) => acc + o.size_bytes, 0)

  return (
    <div className={className}>
      {fileInfos.length} files, <ByteFormatter bytes={allBytes} decimals={1} /> total
    </div>
  )
}
