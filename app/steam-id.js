export function steam2Id(steamid64) {
	const account = BigInt(steamid64) & 0xffffffffn;
	return `STEAM_1:${account & 1n}:${account >> 1n}`;
}
