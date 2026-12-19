const sameText = (a, b) => a.replaceAll('\r\n', '\n') === (b ?? '').replaceAll('\r\n', '\n');
const sameTags = (a, b) => a.length === b.length && a.every(tag => b.includes(tag));

export function uploadRequest(form, published) {
	const request = {};
	if (published) request.id = published.id;
	if (form.path) request.path = form.path;
	if (form.preview) {
		request.preview = form.preview;
		request.upscale = form.upscale;
	}
	if (published && form.changes.trim()) request.changes = form.changes.trim();

	const title = form.title.trim();
	if (!published || title !== published.title) request.title = title;
	if (!published || !sameText(form.description, published.description)) request.description = form.description;
	if (!published || form.visibility !== published.visibility) request.visibility = form.visibility;
	if (!published || !sameTags(form.tags, published.tags)) request.tags = form.tags;
	return request;
}

export function changedFields(request) {
	return ['path', 'preview', 'title', 'description', 'visibility', 'tags'].filter(field => field in request);
}

export function isComplete(request) {
	if (request.title === '' || request.tags?.length === 0) return false;
	if (request.id) return changedFields(request).length > 0;
	return Boolean(request.path && request.description?.trim());
}
