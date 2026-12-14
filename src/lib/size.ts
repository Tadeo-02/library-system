/** File size for people: "872 KB", "1,4 MB". */
export function formatSize(bytes: number): string {
	if (bytes < 1_000_000) return `${Math.max(1, Math.round(bytes / 1000))} KB`;
	return `${(bytes / 1_000_000).toFixed(1).replace('.', ',')} MB`;
}
