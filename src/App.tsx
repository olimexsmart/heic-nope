import "./App.css";
import 'bootstrap-icons/font/bootstrap-icons.css';
import { useRef, useState } from "react";
import { AggregateInfoRow } from "./components/AggregateInfoRow";
import { invoke } from "@tauri-apps/api/core";
import { listen } from '@tauri-apps/api/event';
import { open } from '@tauri-apps/plugin-dialog';
import { dirname, join } from "@tauri-apps/api/path";
import { HeicFileInfo } from "./interfaces/HeicFileInfo";
import FileTable from "./components/FileTable";
import { IconButton } from "./components/IconButton";
import { ConversionSettings, ConversionSettingsModal, OpenModalRef } from "./components/ConversionSettingsModal";

interface ConversionPair {
  input_path: string,
  output_path: string,
}

interface ConversionBundle {
  file_names: ConversionPair[],
  quality: number,
  n_jobs: number
}

interface ProgressUpdate {
  file: string,
  success: boolean,
  message: string,
  completed: number,
  total: number
}


function App() {
  const [fileInfos, setFileInfos] = useState<HeicFileInfo[]>([]);
  const modalRef = useRef<OpenModalRef>(null)

  async function pickFiles() {
    const temp: string[] | null = await open({
      multiple: true,
      directory: false,
      filters: [
        {
          name: 'Only HEIC',
          extensions: ['heic', 'HEIC']
        }
      ]
    });
    // Do somthing only is some files were selected
    if (temp) {
      console.log(temp);
      let newFilesInfo: HeicFileInfo[] = await invoke("get_heic_file_infos", { paths: temp })
      setFileInfos((prev) => [...prev, ...newFilesInfo])
      console.log(newFilesInfo);

    }
  }

  function clearSelection() {
    setFileInfos([])
  }

  async function settingsConfirmed(settings: ConversionSettings) {
    console.log(settings);

    const fileNames = await Promise.all(fileInfos.map(async (hfi) => {
      const newExt = '.jpg';
      const fullName = hfi.name.replace(/\.[^.]+$/, newExt);
      const outFullPath = settings.outputDir
        ? await join(settings.outputDir, fullName)
        : await join(await dirname(hfi.full_path), fullName);

      return {
        input_path: hfi.full_path,
        output_path: outFullPath
      } as ConversionPair

    }))

    const cb = {
      file_names: fileNames,
      n_jobs: settings.nJobs,
      quality: settings.quality
    } as ConversionBundle


    console.log(cb);

    listen<ProgressUpdate>('conversion-progress', (event) => {
      const { file, success, message, completed, total } = event.payload;
      console.log(`[${completed}/${total}] ${message}`);
      // update progress bar or display status in your UI
    });

    console.log(await invoke("convert_image_task", { toConvert: cb }));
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
