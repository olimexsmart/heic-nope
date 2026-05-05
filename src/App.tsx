import "./App.css";
import 'bootstrap-icons/font/bootstrap-icons.css';
import { useEffect, useState } from "react";
import { AggregateInfoRow } from "./components/AggregateInfoRow";
import { invoke } from "@tauri-apps/api/core";
import { listen } from '@tauri-apps/api/event';
import { open } from '@tauri-apps/plugin-dialog';
import { dirname, join } from "@tauri-apps/api/path";
import { MediaFileInfo, MediaKind } from "./interfaces/HeicFileInfo";
import FileTable from "./components/FileTable";
import { IconButton } from "./components/IconButton";
import { ConversionSettingsModal } from "./components/ConversionSettingsModal";
import { ConversionSettings } from "./interfaces/ConversionSettings";
import { ConversionStatus } from "./interfaces/ConversionStatus";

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
  filename: string,
  status: ConversionStatus
}

function App() {
  const [fileInfos, setFileInfos] = useState<Map<string, MediaFileInfo>>(new Map());
  const [isModalOpen, setIsModalOpen] = useState(false);
  const [fileStatuses, setFileStatuses] = useState<Map<string, ConversionStatus>>(new Map());

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let active = true;

    listen<ProgressUpdate>('conversion-progress', (event) => {
      const { filename, status } = event.payload;
      setFileStatuses(prev => new Map(prev).set(filename, status));
    }).then((dispose) => {
      if (active) {
        unlisten = dispose;
      } else {
        dispose();
      }
    });

    return () => {
      active = false;
      if (unlisten) {
        unlisten();
      }
    };
  }, []);

  function clearSelection() {
    setFileInfos(new Map());
    setFileStatuses(new Map());
  }

  function resetFileStatus() {
    setFileStatuses((prev) => {
      const updated = new Map<string, ConversionStatus>();
      prev.forEach((_, key) => updated.set(key, 'idle'));
      return updated;
    });
  }

  async function pickFiles() {
    const temp: string[] | null = await open({
      multiple: true,
      directory: false,
      filters: [
        {
          name: 'HEIC / HEIF / MOV',
          extensions: ['heic', 'heif', 'mov', 'HEIC', 'HEIF', 'MOV']
        }
      ]
    });

    if (temp) {
      const newFilesInfo: MediaFileInfo[] = await invoke("get_media_file_infos", { paths: temp });

      setFileInfos((prev) => {
        const updated = new Map(prev);
        newFilesInfo.forEach(file => {
          updated.set(file.full_path, file);
        });
        return updated;
      });

      resetFileStatus()
    }
  }



  async function settingsConfirmed(settings: ConversionSettings) {
    setIsModalOpen(false);
    resetFileStatus();

    const fileNames = await Promise.all(Array.from(fileInfos.values()).map(async (hfi) => {
      const newExt = targetExtension(hfi.media_kind);
      const fullName = `${hfi.name.replace(/\.[^.]+$/, "")}${newExt}`;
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

    try {
      const result = await invoke<string>("convert_media_task", { toConvert: cb });
      console.info(result);
    } catch (error) {
      console.error("Conversion failed:", error);
      throw error;
    }
  }

  function targetExtension(kind: MediaKind) {
    switch (kind) {
      case "mov":
        return ".mp4";
      case "heic":
      case "unknown":
      default:
        return ".jpg";
    }
  }


  return (
    <div className="d-flex flex-column vh-100 font-monospace text-bg-dark">
      <div className="d-flex flex-row align-items-center pt-3 ps-3 gap-3">
        {/* Top buttons */}
        <IconButton
          variant="primary"
          text="Add files"
          icon="plus-circle"
          isDisabled={Array.from(fileStatuses.values()).some(x => x === 'started')}
          onClick={pickFiles} />
        <IconButton
          variant="danger"
          text="Clear all"
          icon="dash-circle"
          isDisabled={fileInfos.size === 0 || Array.from(fileStatuses.values()).some(x => x === 'started')}
          onClick={clearSelection} />
      </div>
      {/* Table container */}
      {fileInfos.size === 0 ?
        <div className="flex-grow-1 d-flex justify-content-center align-items-center">
          <i className="bi bi-folder-plus placeholder-icon" onClick={pickFiles}></i>
        </div>
        : <FileTable fileInfos={Array.from(fileInfos.values())} fileStatuses={fileStatuses} />}
      {/* Footer */}
      <div className="d-flex flex-row justify-content-between align-items-center">
        <AggregateInfoRow fileInfos={Array.from(fileInfos.values())} className="ms-3" />
        <IconButton
          variant="success"
          text="Next"
          icon="arrow-right"
          onClick={() => setIsModalOpen(true)}
          isDisabled={fileInfos.size === 0 || Array.from(fileStatuses.values()).some(x => x === 'started')}
          className="m-3"
        />
      </div>

      <ConversionSettingsModal
        isOpen={isModalOpen}
        onClose={() => setIsModalOpen(false)}
        onSettingsConfirmed={settingsConfirmed}
      />

    </div>
  );
}

export default App;
