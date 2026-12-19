export function neighbourIndex(current, key, length) {
	if (key === 'ArrowDown') return (current + 1) % length;
	return current <= 0 ? length - 1 : current - 1;
}

export function clickOnEnter(e) {
	if (e.key !== 'Enter' || e.target !== e.currentTarget) return;
	e.preventDefault();
	e.currentTarget.click();
}
