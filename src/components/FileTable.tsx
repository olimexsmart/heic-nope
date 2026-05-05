// FileTable.js
import { ByteFormatter } from './ByteFormatter';
import { MediaFileInfo } from '../interfaces/HeicFileInfo';
import { ConversionStatus } from '../interfaces/ConversionStatus';

interface FileTableProps {
  fileInfos: MediaFileInfo[];
  fileStatuses?: Map<string, ConversionStatus>;
}

const FileTable = ({ fileInfos, fileStatuses = new Map() }: FileTableProps) => {
  const getTypeBadge = (kind: string) => {
    const label = kind === "mov" ? "MOV" : kind === "heic" ? "HEIC" : "UNKNOWN";
    const variant = kind === "mov" ? "info" : "warning";

    return <span className={`badge text-bg-${variant} media-type-badge`}>{label}</span>;
  };

  const getTargetBadge = (kind: string) => {
    const label = kind === "mov" ? "MP4" : "JPG";
    const variant = kind === "mov" ? "success" : "secondary";

    return <span className={`badge text-bg-${variant} media-type-badge`}>{label}</span>;
  };

  const getStatusIcon = (fileName: string) => {
    const status: ConversionStatus = fileStatuses.get(fileName) ?? 'idle';

    switch (status) {
      case 'started':
        return <div className="spinner-border spinner-border-sm text-primary" role="status">
          <span className="visually-hidden">Processing...</span>
        </div>;
      case 'completed':
        return <i className="bi bi-check-circle-fill text-success"></i>;
      case 'error':
        return <i className="bi bi-x-octagon-fill text-danger"></i>;
      default:
        return <span className="text-light">-</span>;
    }
  };

  return (
    <div className="flex-grow-1 overflow-auto m-3 mb-0 border border-secondary">
      <table className="table table-dark table-borderless">
        <thead className="sticky-top table-secondary">
          <tr>
            <th>Name</th>
            <th>Type</th>
            <th>Target</th>
            <th>Size</th>
            <th>Resolution</th>
            <th>Status</th>
          </tr>
        </thead>
        <tbody>
          {fileInfos.map((row) => (
            <tr key={row.full_path}>
              <td>{row.name}</td>
              <td>{getTypeBadge(row.media_kind)}</td>
              <td>{getTargetBadge(row.media_kind)}</td>
              <td><ByteFormatter bytes={row.size_bytes} decimals={1} /></td>
              <td>{row.resolution[0] > 0 ? `${row.resolution[0]}x${row.resolution[1]}` : 'n/a'}</td>
              <td className="text-center">{getStatusIcon(row.full_path)}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
};

export default FileTable;
