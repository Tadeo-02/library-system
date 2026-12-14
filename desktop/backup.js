// Copies the database before an update. The app must be closed.
import { copyFileSync, existsSync, mkdirSync, readdirSync, readFileSync, rmSync } from 'node:fs';
import path from 'node:path';

const PARTS = ['', '-wal', '-shm'];

/** How many to keep: the number picked in the app's Backups screen (src-tauri/src/backup.rs). */
function backupsToKeep(dataDir) {
	try {
		const { keep } = JSON.parse(readFileSync(path.join(dataDir, 'backup-settings.json'), 'utf8'));
		if (Number.isInteger(keep) && keep >= 1) return keep;
	} catch {
		// no settings saved yet
	}
	return 14;
}

/** The day a backup was made, on this computer's clock. Names hold the time in UTC. */
function localDay(name) {
	const [day, time] = name.slice('library-'.length).split('T');
	return new Date(`${day}T${time.slice(0, 8).replaceAll('-', ':')}Z`).toDateString();
}

/** Copies `database` into the backups folder that the app also uses. */
export function backupDatabase(database, now = new Date()) {
	if (!existsSync(database)) return null;
	const dir = path.join(path.dirname(database), 'backups');
	mkdirSync(dir, { recursive: true });
	const stamp = now.toISOString().replaceAll(':', '-').slice(0, 19);
	const target = path.join(dir, `library-${stamp}.db`);
	// After a crash the newest sales can still be in the -wal file.
	for (const part of ['', '-wal']) {
		if (existsSync(database + part)) copyFileSync(database + part, target + part);
	}
	// Same rule as `rotate` in src-tauri/src/backup.rs: the newest few, plus the newest of each
	// of the last few days, so many backups in one day can't push out the earlier days.
	const keep = backupsToKeep(path.dirname(database));
	const days = new Set();
	const old = readdirSync(dir)
		.filter((name) => /^library-[\dT-]+\.db$/.test(name))
		.sort()
		.reverse()
		.filter((name, i) => {
			const day = localDay(name);
			const firstOfDay = !days.has(day);
			days.add(day);
			return i >= keep && !(firstOfDay && days.size <= keep);
		});
	for (const name of old) {
		for (const part of PARTS) rmSync(path.join(dir, name + part), { force: true });
	}
	return target;
}
