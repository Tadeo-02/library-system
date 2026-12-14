// Where the installed app, its shortcuts and its data live.
import { spawnSync } from 'node:child_process';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

export const isWindows = process.platform === 'win32';
export const isLinux = process.platform === 'linux';
const home = os.homedir();

/** The checkout (the folder that holds package.json). */
export const repoDir = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
export const iconsDir = path.join(repoDir, 'src-tauri', 'icons');

const exe = isWindows ? 'library-system.exe' : 'library-system';
export const builtBinary = path.join(repoDir, 'src-tauri', 'target', 'release', exe);

const shareDir = process.env.XDG_DATA_HOME || path.join(home, '.local', 'share');
const roaming = process.env.APPDATA || path.join(home, 'AppData', 'Roaming');
const local = process.env.LOCALAPPDATA || path.join(home, 'AppData', 'Local');

/** The installed program. Kept apart from the data, so uninstalling can't touch it. */
export const installedBinary = isWindows
	? path.join(local, 'Programs', 'LibrarySystem', exe)
	: path.join(shareDir, 'library-system', 'bin', exe);

/** The app's own data folder (Tauri's app_data_dir). */
export const dataDir = path.join(isWindows ? roaming : shareDir, 'com.tadeo.librarysystem');
export const database = path.join(dataDir, 'library.db');

export const menuEntry = isWindows
	? path.join(roaming, 'Microsoft', 'Windows', 'Start Menu', 'Programs', 'Library System.lnk')
	: path.join(shareDir, 'applications', 'library-system.desktop');

export const iconThemeDir = path.join(shareDir, 'icons', 'hicolor');

/** Icon files in the user's icon theme, by size. */
export const iconTargets = [
	['32x32', '32x32.png'],
	['128x128', '128x128.png'],
	['256x256', '128x128@2x.png']
].map(([size, source]) => ({
	source: path.join(iconsDir, source),
	target: path.join(iconThemeDir, size, 'apps', 'library-system.png')
}));

/** The shortcut on the desktop itself. The folder's name depends on the system language. */
export function desktopIcon() {
	if (isWindows) return null; // the Start Menu entry is enough
	const found = spawnSync('xdg-user-dir', ['DESKTOP'], { encoding: 'utf8' }).stdout?.trim();
	// Without a desktop folder, xdg-user-dir answers with the home folder.
	const dir = found && path.resolve(found) !== path.resolve(home) ? found : null;
	return dir && path.join(dir, 'library-system.desktop');
}
