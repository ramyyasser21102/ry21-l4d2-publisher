export function addText(current, added) {
	if (!added) return current;
	return current.trim() ? `${current.trimEnd()}\n\n${added}` : added;
}
