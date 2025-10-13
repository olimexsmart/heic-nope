import { Modal } from "bootstrap";
import React, { useEffect, useImperativeHandle, useState } from "react";
import { open } from '@tauri-apps/plugin-dialog';
import { invoke } from "@tauri-apps/api/core";

export interface OpenModalRef {
  openModal: () => void
}

export interface ConversionSettings {
  outputDir: string | null,
  quality: number,
  nJobs: number
}

export interface ConversionSettingsConfirm {
  settingsConfirmed: (conversionSettings: ConversionSettings) => void,
  ref: React.Ref<OpenModalRef>
}

export const ConversionSettingsModal = (onSettingsConfirmed: ConversionSettingsConfirm) => {
  const [outputDir, setOutputDir] = useState<string | null>(null);
  const [quality, setQuality] = useState<number>(75);
  const [nJobs, setNJobs] = useState<number>(4);
  const [maxJobs, setMaxJobs] = useState<number>(8);

  useEffect(() => {
    // define an async function inside the effect
    const fetchCpus = async () => {
      const cpus = await invoke<number>("get_n_cpus", {});
      setMaxJobs(cpus);
      console.log(cpus);
    };

    fetchCpus(); // then call it
  }, []);

  useImperativeHandle(onSettingsConfirmed.ref, () => ({
    openModal() {
      // TODO get N cores from backend to get max job number

      // Bootstrap 5 JS API
      const modalElement = document.getElementById("exampleModal");
      if (!modalElement) return;
      const modal = new Modal(modalElement);
      modal.show();
    }
  }))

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
            <button type="button" className="btn-close" data-bs-dismiss="modal" aria-label="Close"></button>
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
            {/* TODO display the selected number */}
            <label htmlFor="qualityRange" className="form-label">Quality (100 is best quality)</label>
            <input type="range" className="form-range" min="0" max="100" step={1} id="qualityRange"
              value={quality} onChange={(e) => setQuality(Number(e.target.value))}></input>
            {/* CONCURRENT JOBS */}
            <label htmlFor="jobsRange" className="form-label">Concurrent Jobs</label>
            <input type="range" className="form-range" min="1" max={maxJobs} step={1} id="jobsRange"
              value={nJobs} onChange={(e) => setNJobs(Number(e.target.value))}></input>
          </div>
          <div className="modal-footer">
            {/* <button type="button" className="btn btn-secondary" data-bs-dismiss="modal">Close</button> */}
            <button type="button" className="btn btn-primary"
              disabled={outputDir !== null && outputDir.length === 0}
              onClick={() => onSettingsConfirmed.settingsConfirmed({
                quality: quality,
                nJobs: nJobs,
                outputDir: outputDir
              })}>Start Converting</button>
          </div>
        </div>
      </div>
    </div>
  )
}