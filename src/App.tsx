import "./App.css";
import 'bootstrap-icons/font/bootstrap-icons.css';
import { useRef, useState } from "react";
import { AggregateInfoRow } from "./components/AggregateInfoRow";
import { invoke } from "@tauri-apps/api/core";
import { open } from '@tauri-apps/plugin-dialog';
import { HeicFileInfo } from "./interfaces/HeicFileInfo";
import FileTable from "./components/FileTable";
import { IconButton } from "./components/IconButton";
import { ConversionSettings, ConversionSettingsModal, OpenModalRef } from "./components/ConversionSettingsModal";

interface ConversionBundle {
  input_path: string,
  output_path: string,
  quality: number
}


function App() {
  const [fileInfos, setFileInfos] = useState<HeicFileInfo[]>([]);
  const [filePaths, setFilePaths] = useState<string[]>([]);
  const modalRef = useRef<OpenModalRef>(null)

  async function pickFiles() {
    const temp: string[] | null = await open({
      multiple: true,
      directory: false,
      filters: [
        {
          name: 'Only HEIC',
          extensions: ['heic']
        }
      ]
    });
    // Do somthing only is some files were selected
    if (temp) {
      console.log(temp);
      setFilePaths((prev) => [...prev, ...temp])
      let newFilesInfo: HeicFileInfo[] = await invoke("get_heic_file_infos", { paths: temp })
      setFileInfos((prev) => [...prev, ...newFilesInfo])
      console.log(newFilesInfo);

    }
  }

  async function startConversion() {
    let bundles = filePaths.map((x) => {
      return {
        input_path: x,
        output_path: x + '.jpeg', // TODO replace extension (do it in backend)
        quality: 30
      } as ConversionBundle
    })

    console.log(bundles);

    console.log(await invoke("convert_image_task", { toConvert: bundles[0] }));

  }

  function clearSelection() {
    setFileInfos([])
    setFilePaths([]) // TODO remove one array and make backend return this association
  }

  function settingsConfirmed(settings: ConversionSettings) {
    console.log(settings);
    
  }


  return (
    <div className="d-flex flex-column vh-100 font-monospace">
      <div className="d-flex flex-row align-items-center pt-3 ps-3 gap-3">
        {/* Top buttons */}
        <IconButton variant="primary" text="Add files" icon="plus-circle" onClick={pickFiles} />
        <IconButton variant="danger" text="Clear all" icon="dash-circle" onClick={clearSelection} />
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
          onClick={() => modalRef.current?.openModal()} isDisabled={fileInfos.length === 0} className="m-3" />
      </div>

      <ConversionSettingsModal ref={modalRef} settingsConfirmed={settingsConfirmed}></ConversionSettingsModal>

    </div>
  );
}

export default App;
