// The shortcuts: app menu and desktop on Linux, Start Menu on Windows.
import { spawnSync } from 'node:child_process';
import {
	chmodSync,
	copyFileSync,
	existsSync,
	mkdirSync,
	rmSync,
	utimesSync,
	writeFileSync
} from 'node:fs';
import path from 'node:path';
import {
	desktopIcon,
	iconTargets,
	iconThemeDir,
	installedBinary,
	isWindows,
	menuEntry
} from './config.js';

/** Quotes one argument for a .desktop Exec line. */
export function desktopArg(value) {
	const quoted = `"${value.replace(/(["`$\\])/g, '\\$1')}"`;
	// The spec unescapes backslashes once more before splitting, and % starts a field code.
	return quoted.replaceAll('\\', '\\\\').replaceAll('%', '%%');
}

export function desktopEntry(binary) {
	return [
		'[Desktop Entry]',
		'Type=Application',
		'Name=Library System',
		'GenericName=Punto de venta',
		'Comment=Catálogo, stock, precios y ventas para librerías y comiquerías',
		`Exec=${desktopArg(binary)}`,
		'Icon=library-system',
		'Terminal=false',
		'Categories=Office;',
		// The window's app id (Wayland) and class (X11), so docks show this icon.
		'StartupWMClass=library-system',
		''
	].join('\n');
}

function installLinux() {
	for (const { source, target } of iconTargets) {
		mkdirSync(path.dirname(target), { recursive: true });
		copyFileSync(source, target);
	}
	// A newer folder date makes desktops skip an old icon cache that doesn't list our icon.
	const now = new Date();
	utimesSync(iconThemeDir, now, now);
	mkdirSync(path.dirname(menuEntry), { recursive: true });
	writeFileSync(menuEntry, desktopEntry(installedBinary));
	// Optional helpers: the shortcut also works where these are missing.
	spawnSync('update-desktop-database', [path.dirname(menuEntry)], { stdio: 'ignore' });
	console.log(`App menu: ${menuEntry}`);

	const icon = desktopIcon();
	if (icon && existsSync(path.dirname(icon))) {
		copyFileSync(menuEntry, icon);
		chmodSync(icon, 0o755);
		// GNOME only starts desktop icons that are marked as trusted.
		spawnSync('gio', ['set', icon, 'metadata::trusted', 'true'], { stdio: 'ignore' });
		console.log(`Desktop: ${icon}`);
	}
}

function installWindows() {
	const script = [
		'$link = (New-Object -ComObject WScript.Shell).CreateShortcut($env:LS_LNK)',
		'$link.TargetPath = $env:LS_EXE',
		'$link.Description = "Library System"',
		'$link.Save()'
	].join('; ');
	const result = spawnSync(
		'powershell.exe',
		['-NoProfile', '-NonInteractive', '-Command', script],
		{
			env: { ...process.env, LS_LNK: menuEntry, LS_EXE: installedBinary },
			windowsHide: true,
			encoding: 'utf8'
		}
	);
	if (result.status !== 0) {
		throw new Error(`Could not create ${menuEntry}: ${result.stderr || result.error}`);
	}
	console.log(`Start Menu: ${menuEntry}`);
}

export function installShortcuts() {
	if (isWindows) installWindows();
	else installLinux();
}

export function removeShortcuts() {
	const files = isWindows
		? [menuEntry]
		: [menuEntry, desktopIcon(), ...iconTargets.map((i) => i.target)];
	for (const file of files) {
		if (!file || !existsSync(file)) continue;
		rmSync(file);
		console.log(`Removed ${file}`);
	}
	if (!isWindows) {
		spawnSync('update-desktop-database', [path.dirname(menuEntry)], { stdio: 'ignore' });
	}
}
