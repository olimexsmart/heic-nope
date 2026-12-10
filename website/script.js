const translations = {
  en: {
    title: "HEIC-Nope — iPhone media, made easy.",
    description: "Convert iPhone photos and videos. HEIC to JPEG, MOV to MP4. A simple, offline desktop app for Windows, macOS and Linux.",
    headline: "Converto iphone media to formats used by the ",
    headlineAccent: "normal people.",
    privacy: "All conversion are performed locally, using the CPU you paid for. No cloud, No Internet connection needed.",
    github: "View on GitHub",
    language: "Language",
    home: "HEIC-Nope home",
    formats: "Converts HEIC to JPEG and MOV to MP4",
    downloads: "Download HEIC-Nope",
    downloadFor: "Download HEIC-Nope for {platform}",
    windowsInstaller: "x64 portable ZIP",
  },
  it: {
    title: "HEIC-Nope — Foto e video dell’iPhone, senza complicazioni.",
    description: "Converti foto e video dell’iPhone. Da HEIC a JPEG, da MOV a MP4. Una semplice app desktop offline per Windows, macOS e Linux.",
    headline: "Converti foto e video dell’iPhone nei formati usati dalla ",
    headlineAccent: "gente normale.",
    privacy: "Tutte le conversioni avvengono sul tuo computer, usando la CPU che hai pagato. Niente cloud, nessuna connessione Internet necessaria.",
    github: "Vedi su GitHub",
    language: "Lingua",
    home: "Pagina iniziale di HEIC-Nope",
    formats: "Converte HEIC in JPEG e MOV in MP4",
    downloads: "Scarica HEIC-Nope",
    downloadFor: "Scarica HEIC-Nope per {platform}",
    windowsInstaller: "ZIP portatile x64",
  },
  fr: {
    title: "HEIC-Nope — Les photos et vidéos de l’iPhone, en toute simplicité.",
    description: "Convertis les photos et vidéos de ton iPhone. HEIC en JPEG, MOV en MP4. Une application simple et hors ligne pour Windows, macOS et Linux.",
    headline: "Convertis les photos et vidéos de ton iPhone dans les formats utilisés par les ",
    headlineAccent: "gens normaux.",
    privacy: "Toutes les conversions se font sur ton ordinateur, avec le processeur que tu as payé. Aucun cloud, aucune connexion Internet nécessaire.",
    github: "Voir sur GitHub",
    language: "Langue",
    home: "Accueil de HEIC-Nope",
    formats: "Convertit HEIC en JPEG et MOV en MP4",
    downloads: "Télécharger HEIC-Nope",
    downloadFor: "Télécharger HEIC-Nope pour {platform}",
    windowsInstaller: "ZIP portable x64",
  },
  de: {
    title: "HEIC-Nope — iPhone-Fotos und -Videos, ganz einfach.",
    description: "Konvertiere iPhone-Fotos und -Videos. HEIC zu JPEG, MOV zu MP4. Eine einfache Offline-Desktop-App für Windows, macOS und Linux.",
    headline: "Konvertiere iPhone-Fotos und -Videos in Formate für ",
    headlineAccent: "ganz normale Menschen.",
    privacy: "Alle Konvertierungen laufen lokal, mit der CPU, für die du bezahlt hast. Keine Cloud, keine Internetverbindung nötig.",
    github: "Auf GitHub ansehen",
    language: "Sprache",
    home: "HEIC-Nope Startseite",
    formats: "Konvertiert HEIC zu JPEG und MOV zu MP4",
    downloads: "HEIC-Nope herunterladen",
    downloadFor: "HEIC-Nope für {platform} herunterladen",
    windowsInstaller: "x64 portables ZIP",
  },
};

const languageSelect = document.getElementById("language");

function setLanguage(language) {
  const selected = Object.hasOwn(translations, language) ? language : "en";
  const text = translations[selected];
  document.documentElement.lang = selected;
  document.title = text.title;
  document.querySelector('meta[name="description"]').content = text.description;
  document.querySelectorAll("[data-i18n]").forEach((element) => {
    element.textContent = text[element.dataset.i18n];
  });
  document.querySelectorAll("[data-i18n-aria]").forEach((element) => {
    element.setAttribute("aria-label", text[element.dataset.i18nAria]);
  });
  document.querySelectorAll(".download").forEach((element) => {
    const platform = [...element.querySelector(".download-label").children]
      .map((label) => label.textContent).join(" ");
    element.setAttribute("aria-label", text.downloadFor.replace("{platform}", platform));
  });
  languageSelect.value = selected;
}

languageSelect.addEventListener("change", () => setLanguage(languageSelect.value));
// Always start in English, including when the browser restores form values.
setLanguage("en");

// Direct versioned links in the HTML work without JavaScript. When GitHub is
// available, resolve the actual latest release assets instead of guessing names.
const repository = "olimexsmart/heic-nope";
const assetMatchers = {
  windows: (name) => /_x86_64-pc-windows-msvc\.zip$/i.test(name),
  "mac-arm": (name) => /_aarch64-apple-darwin\.zip$/i.test(name),
  "mac-intel": (name) => /_x86_64-apple-darwin\.zip$/i.test(name),
  linux: (name) => /_x86_64-unknown-linux-gnu\.tar\.gz$/i.test(name),
};

async function updateDownloads() {
  const controller = new AbortController();
  const timeout = setTimeout(() => controller.abort(), 5000);
  try {
    const response = await fetch(`https://api.github.com/repos/${repository}/releases/latest`, {
      headers: { Accept: "application/vnd.github+json" },
      signal: controller.signal,
      credentials: "omit",
      referrerPolicy: "no-referrer",
    });
    if (!response.ok) return;
    const release = await response.json();
    if (!Array.isArray(release.assets)) return;

    // Update as a group so every button and the version refer to one release.
    const resolved = Object.entries(assetMatchers).map(([platform, matches]) => ({
      platform,
      asset: release.assets.find((asset) => typeof asset.name === "string" && matches(asset.name)),
    }));
    if (resolved.some(({ asset }) => !asset || typeof asset.browser_download_url !== "string"
      || !asset.browser_download_url.startsWith(`https://github.com/${repository}/releases/download/`))) return;

    for (const { platform, asset } of resolved) {
      document.querySelector(`[data-platform="${platform}"]`).href = asset.browser_download_url;
    }
    if (typeof release.tag_name === "string") {
      document.getElementById("version").textContent = release.tag_name;
    }
  } catch {
    // Network failures and API rate limits retain the static version's links.
  } finally {
    clearTimeout(timeout);
  }
}

updateDownloads();
