HEIC-Nope website

Upload index.html, style.css and script.js together to any static web host.
No build, dependencies, environment variables or server code are required.
You can also open index.html directly to view the page locally.

The four buttons target Windows x64, macOS Apple Silicon, macOS Intel and
Linux x64 tar.gz. The initial URLs in index.html use the expected v1.2.1
release filenames. Confirm or replace them when publishing the portable archives.

script.js optionally checks the public GitHub releases API and updates all
four URLs and the version when a newer complete release is available.
While the repository is private, that request fails quietly and leaves
the initial URLs in place. Do not add a GitHub access token to this site.

The page uses local CSS, system fonts and inline SVG icons. GitHub is the
only external service used. Delete the script tag in index.html if you
prefer to manage the release links manually without an API request.

The layout fits standard desktop and mobile screens without scrolling.
Scrolling remains available at extreme screen sizes or browser zoom so
content and download buttons are never clipped.

Windows downloads are portable ZIPs; macOS ZIPs contain an app bundle.
Download links use versioned Rust target names from scripts/package.py.
