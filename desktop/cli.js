// `npm run desktop:install`, `npm run desktop:uninstall` and `npm run update`.
import { spawnSync } from 'node:child_process';
import {
	copyFileSync,
	existsSync,
	mkdirSync,
	readdirSync,
	readlinkSync,
	renameSync,
	rmSync
} from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { backupDatabase } from './backup.js';
import {
	builtBinary,
	database,
	dataDir,
	installedBinary,
	isLinux,
	isWindows,
	repoDir
} from './config.js';
import { installShortcuts, removeShortcuts } from './shortcut.js';

/** Runs a command in the checkout, showing its output. Throws if it fails. */
function run(command, args) {
	const result = spawnSync(command, args, {
		cwd: repoDir,
		stdio: 'inherit',
		// npm is npm.cmd on Windows, which needs a shell.
		shell: isWindows && command === 'npm'
	});
	if (result.error) throw result.error;
	if (result.status !== 0) throw new Error(`\`${command} ${args.join(' ')}\` failed`);
}

function git(...args) {
	const result = spawnSync('git', args, { cwd: repoDir, encoding: 'utf8' });
	if (result.status !== 0) throw new Error(result.stderr || `git ${args[0]} failed`);
	return result.stdout.trim();
}

function appIsRunning() {
	if (isWindows) {
		const list = spawnSync('tasklist', ['/FI', 'IMAGENAME eq library-system.exe'], {
			encoding: 'utf8'
		});
		return /library-system\.exe/i.test(list.stdout ?? '');
	}
	return readdirSync('/proc').some((pid) => {
		if (!/^\d+$/.test(pid)) return false;
		try {
			const exe = readlinkSync(`/proc/${pid}/exe`).replace(/ \(deleted\)$/, '');
			return path.basename(exe) === 'library-system';
		} catch {
			return false; // gone already, or another user's
		}
	});
}

function requireClosed() {
	if (appIsRunning()) throw new Error('Library System is open. Close it and try again.');
}

function install() {
	if (isWindows) requireClosed(); // Windows can't replace a running program
	console.log('Building the app (the first time takes a few minutes)…');
	run('npm', ['run', 'tauri', '--', 'build', '--no-bundle']);
	mkdirSync(path.dirname(installedBinary), { recursive: true });
	// Copy next to it, then swap: a stopped copy never leaves half a program.
	const fresh = `${installedBinary}.new`;
	copyFileSync(builtBinary, fresh);
	renameSync(fresh, installedBinary);
	console.log(`\nProgram: ${installedBinary}`);
	installShortcuts();
	console.log(`Data: ${dataDir}`);
	console.log('Installed. Open "Library System" from its shortcut.');
}

function uninstall() {
	if (isWindows) requireClosed();
	removeShortcuts();
	if (existsSync(installedBinary)) {
		rmSync(installedBinary);
		console.log(`Removed ${installedBinary}`);
	}
	console.log(`Your data is still in ${dataDir}`);
}

function update() {
	const branch = git('rev-parse', '--abbrev-ref', 'HEAD');
	if (branch !== 'main') {
		throw new Error(
			`Updates come from main, but this is "${branch}". Run \`git switch main\` first.`
		);
	}
	if (git('status', '--porcelain')) {
		throw new Error('There are changes that are not committed. Commit or stash them first.');
	}
	requireClosed();
	run('git', ['pull', '--ff-only', 'origin', 'main']);
	run('npm', ['ci', '--no-audit', '--no-fund']);
	const backup = backupDatabase(database);
	if (backup) console.log(`Database backup: ${backup}`);
	// A new process, so changes to these scripts that came with the pull are used.
	run(process.execPath, [fileURLToPath(import.meta.url), 'install']);
}

const commands = { install, uninstall, update };
const command = commands[process.argv[2]];
try {
	if (!isLinux && !isWindows) throw new Error('Only Linux and Windows are supported.');
	if (!command) throw new Error(`Use one of: ${Object.keys(commands).join(', ')}`);
	command();
} catch (error) {
	console.error(`\n${error.message}`);
	process.exitCode = 1;
}
