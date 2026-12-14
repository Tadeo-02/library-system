// Copies the database before an update. The app must be closed.
import { copyFileSync, existsSync, mkdirSync, readdirSync, rmSync } from 'node:fs';
import path from 'node:path';

const KEPT = 5;
const PARTS = ['', '-wal'];

/** Copies `database` into a backups folder next to it and keeps the newest few. */
export function backupDatabase(database, now = new Date()) {
	if (!existsSync(database)) return null;
	const dir = path.join(path.dirname(database), 'backups');
	mkdirSync(dir, { recursive: true });
	const stamp = now.toISOString().replaceAll(':', '-').slice(0, 19);
	const target = path.join(dir, `library-${stamp}.db`);
	// After a crash the newest sales can still be in the -wal file.
	for (const part of PARTS) {
		if (existsSync(database + part)) copyFileSync(database + part, target + part);
	}
	const old = readdirSync(dir)
		.filter((name) => /^library-[\dT-]+\.db$/.test(name))
		.sort()
		.slice(0, -KEPT);
	for (const name of old) {
		for (const part of PARTS) rmSync(path.join(dir, name + part), { force: true });
	}
	return target;
}
