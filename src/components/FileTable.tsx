// FileTable.js
import { ByteFormatter } from './ByteFormatter';
import { HeicFileInfo } from '../interfaces/HeicFileInfo';


const FileTable = ({ fileInfos }: { fileInfos: HeicFileInfo[] }) => {
  return (
    <div className="flex-grow-1 overflow-auto p-3">
      <table className="table table-striped table-bordered">
        <thead className="table-dark">
          <tr>
            <th>Name</th>
            <th>Size</th>
            <th>Resolution</th>
          </tr>
        </thead>
        <tbody>
          {fileInfos.map((row) => (
            <tr key={row.name}>
              <td>{row.name}</td>
              <td><ByteFormatter bytes={row.size_bytes} decimals={1} /></td>
              <td>{row.resolution[0]}x{row.resolution[1]}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
};

export default FileTable;