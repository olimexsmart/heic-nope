import { Modal } from "bootstrap";
import { useEffect, useState } from "react";
import { open } from '@tauri-apps/plugin-dialog';
import { invoke } from "@tauri-apps/api/core";
import { ConversionSettings } from "../interfaces/ConversionSettings";


interface ConversionSettingsModalProps {
  isOpen: boolean;
  onClose: () => void;
  onSettingsConfirmed: (settings: ConversionSettings) => void;
}

export const ConversionSettingsModal = ({
  isOpen,
  onClose,
  onSettingsConfirmed
}: ConversionSettingsModalProps) => {
  const [outputDir, setOutputDir] = useState<string | null>(null);
  const [quality, setQuality] = useState<number>(75);
  const [nJobs, setNJobs] = useState<number>(6);
  const [maxJobs, setMaxJobs] = useState<number>(8);

  useEffect(() => {
    const fetchCpus = async () => {
      const cpus = await invoke<number>("get_n_cpus", {});
      setMaxJobs(cpus);
      setNJobs(Math.ceil(cpus * 0.9))
    };

    fetchCpus();
  }, []);

useEffect(() => {
  const modalElement = document.getElementById("exampleModal");
  if (!modalElement) return;

  // Get existing instance or create new one
  let modal = Modal.getInstance(modalElement);
  if (!modal) {
    modal = new Modal(modalElement);
  }

  if (isOpen) {
    modal.show();
  } else {
    modal.hide();
  }
}, [isOpen]);

  const handleConfirm = () => {
    onSettingsConfirmed({
      quality,
      nJobs,
      outputDir
    });
  };

  async function selectOutputDirectory() {
    const temp: string | null = await open({
      multiple: false,
      directory: true,
    });
    setOutputDir(temp)
  }

  return (
    <div className="modal fade" id="exampleModal" tabIndex={-1} aria-labelledby="exampleModalLabel" aria-hidden="true">
      <div className="modal-dialog">
        <div className="modal-content">
          <div className="modal-header">
            <h1 className="modal-title fs-5" id="exampleModalLabel">Settings</h1>
            {/* data-bs-dismiss="modal" aria-label="Close" */}
            <button type="button" className="btn-close" data-bs-dismiss="modal" onClick={onClose}></button>
          </div>
          <div className="modal-body">
            {/* OUTPUT DIRECTORY */}
            <label className="form-label" htmlFor="checkDefault">
              Output directory
              {
                outputDir !== null && outputDir.length !== 0 &&
                <i className="bi bi-check2 ms-3"></i>
              }
              {
                outputDir !== null && outputDir.length === 0 &&
                <i className="bi bi-x ms-3"></i>
              }
            </label>
            <div className="row d-flex">
              <div className="input-group mb-3">
                <div className="input-group-text">
                  <input className="form-check-input mt-0 me-1" type="checkbox" id="checkDefault"
                    onChange={(e) => e.target.checked ? setOutputDir(null) : setOutputDir("")}
                    defaultChecked></input>
                  <label className="form-check-label" htmlFor="checkDefault">
                    Same as input
                  </label>
                </div>
                <button className="btn btn-primary" type="button" disabled={outputDir === null}
                  onClick={selectOutputDirectory}>Select directory</button>
              </div>
            </div>
            {/* QUALITY */}
            <label htmlFor="qualityRange" className="form-label">JPEG quality {quality}%</label>
            <input type="range" className="form-range" min="0" max="100" step={5} id="qualityRange"
              value={quality} onChange={(e) => setQuality(Number(e.target.value))}></input>
            <div className="form-text text-light-emphasis">
              Used for HEIC / HEIF files only. MOV files are converted to MP4 with the default video profile.
            </div>
            {/* CONCURRENT JOBS */}
            <label htmlFor="jobsRange" className="form-label">Concurrent Jobs: {nJobs} ({maxJobs} is max)</label>
            <input type="range" className="form-range" min="1" max={maxJobs} step={1} id="jobsRange"
              value={nJobs} onChange={(e) => setNJobs(Number(e.target.value))}></input>
          </div>
          <div className="modal-footer">
            <button
              type="button"
              className="btn btn-primary"
              disabled={outputDir !== null && outputDir.length === 0}
              onClick={handleConfirm}
            >
              Start Converting
            </button>
          </div>
        </div>
      </div>
    </div>
  )
}
