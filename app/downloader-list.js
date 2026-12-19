export function isRunning({ waiting, transaction }) {
	return !waiting && !transaction.finished && !transaction.error;
}

export function addWaiting(jobs, additions, key) {
	const listed = new Set(jobs.filter(job => job.waiting || isRunning(job)).map(job => job[key]));
	const waiting = additions
		.filter(addition => !listed.has(addition[key]))
		.map(addition => ({ ...addition, waiting: true, transaction: { progress: 0 } }));
	return [...jobs, ...waiting];
}

function displayRank(job) {
	if (job.waiting) return 2;
	if (!isRunning(job)) return 3;
	return job.transaction.progress > 0 ? 0 : 1;
}

export function inDisplayOrder(jobs) {
	return [...jobs].sort((a, b) => displayRank(a) - displayRank(b));
}
