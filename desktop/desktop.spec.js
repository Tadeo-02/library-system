import { existsSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { backupDatabase } from './backup.js';
import { desktopArg, desktopEntry } from './shortcut.js';

describe('desktop entry', () => {
	it('quotes paths with spaces and special characters', () => {
		expect(desktopArg('/home/a b/app')).toBe('"/home/a b/app"');
		expect(desktopArg('/50%/$x')).toBe('"/50%%/\\\\$x"');
		expect(desktopEntry('/opt/app')).toContain('\nExec="/opt/app"\n');
	});
});

describe('backupDatabase', () => {
	let dir;
	beforeEach(() => (dir = mkdtempSync(path.join(os.tmpdir(), 'library-backup-'))));
	afterEach(() => rmSync(dir, { recursive: true }));

	it('does nothing before the first start', () => {
		expect(backupDatabase(path.join(dir, 'library.db'))).toBeNull();
	});

	it('copies the database with its -wal file and keeps as many as the app does', () => {
		const db = path.join(dir, 'library.db');
		writeFileSync(db, 'data');
		writeFileSync(`${db}-wal`, 'newest');
		writeFileSync(path.join(dir, 'backup-settings.json'), '{"extra_dir":null,"keep":5}');
		const made = [1, 2, 3, 4, 5, 6, 7].map((day) => backupDatabase(db, new Date(2027, 0, day, 12)));
		expect(readFileSync(made[6], 'utf8')).toBe('data');
		expect(readFileSync(`${made[6]}-wal`, 'utf8')).toBe('newest');
		expect(existsSync(made[1])).toBe(false);
		expect(existsSync(made[2])).toBe(true);
		expect(readdirSync(path.join(dir, 'backups'))).toHaveLength(10);
		expect(readFileSync(db, 'utf8')).toBe('data');
	});

	it('keeps the earlier days when one day has many', () => {
		const db = path.join(dir, 'library.db');
		writeFileSync(db, 'data');
		writeFileSync(path.join(dir, 'backup-settings.json'), '{"keep":3}');
		const early = [1, 2, 3, 4].map((day) => backupDatabase(db, new Date(2027, 0, day, 12)));
		const busy = [1, 2, 3, 4, 5].map((min) => backupDatabase(db, new Date(2027, 0, 5, 12, min)));
		expect([...early, ...busy].map((file) => existsSync(file))).toEqual([
			false,
			false,
			true,
			true,
			false,
			false,
			true,
			true,
			true
		]);
	});
});
