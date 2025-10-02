import "./App.css";
import 'bootstrap-icons/font/bootstrap-icons.css';
import { useState } from "react";
import { AggregateInfoRow } from "./components/AggregateInfoRow";
import { invoke } from "@tauri-apps/api/core";
import { open } from '@tauri-apps/plugin-dialog';
import { HeicFileInfo } from "./interfaces/HeicFileInfo";
import FileTable from "./components/FileTable";
import { IconButton } from "./components/IconButton";



function App() {
  const [fileInfos, setFileInfos] = useState<HeicFileInfo[]>([]);

  async function pickFiles() {
    const file = await open({
      multiple: true,
      directory: false,
      filters: [
        {
          name: 'Only HEIC',
          extensions: ['heic']
        }
      ]
    });
    console.log(file);
    let newFilesInfo: HeicFileInfo[] = await invoke("get_heic_file_infos", { paths: file })
    setFileInfos((prev) => [...prev, ...newFilesInfo])
  }

  return (
    <div className="d-flex flex-column vh-100 font-monospace">
      <div className="d-flex flex-row align-items-center pt-3 ps-3 gap-3">
        {/* Top buttons */}
        <IconButton variant="primary" text="Add files" icon="plus-circle" onClick={pickFiles} />
        <IconButton variant="danger" text="Clear all" icon="dash-circle" onClick={() => setFileInfos([])} />
      </div>
      {/* Table container */}
      {fileInfos.length === 0 ? 
      <div className="flex-grow-1 d-flex justify-content-center align-items-center">
        <i className="bi bi-folder-plus placeholder-icon" onClick={pickFiles}></i>
      </div>
        : <FileTable fileInfos={fileInfos} />}
      {/* Footer */}
      <div className="d-flex flex-row justify-content-between align-items-center">
        <AggregateInfoRow fileInfos={fileInfos} className="ms-3" />
        <IconButton variant="success" text="Next" icon="arrow-right" 
        onClick={() => setFileInfos([])} isDisabled={fileInfos.length === 0} className="m-3" />
      </div>
    </div>
  );
}

export default App;
