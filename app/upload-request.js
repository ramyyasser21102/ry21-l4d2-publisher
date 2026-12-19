import { hasNeededTags } from './tags.js';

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

	if (form.images) request.images = form.images;

	const title = form.title.trim();
	if (!published || title !== published.title) request.title = title;
	if (!published || !sameText(form.description, published.description)) request.description = form.description;
	if (!published || form.visibility !== published.visibility) request.visibility = form.visibility;
	if (!published || !sameTags(form.tags, published.tags)) request.tags = form.tags;
	return request;
}

export function changedFields(request) {
	return ['path', 'preview', 'title', 'description', 'visibility', 'tags', 'images'].filter(field => field in request);
}

export function missingFields(request, tagGroups) {
	const missing = {
		path: !request.id && !request.path,
		title: request.title === '',
		description: !request.id && !request.description?.trim(),
		tags: !!request.tags && !hasNeededTags(request.tags, tagGroups),
	};
	return Object.keys(missing).filter(field => missing[field]);
}

export function isComplete(request, tagGroups) {
	return missingFields(request, tagGroups).length === 0 && changedFields(request).length > 0;
}

export function editedFields(form, start) {
	return Object.keys(start).filter(field => Array.isArray(start[field])
		? !sameTags(form[field], start[field])
		: !sameText(form[field] ?? '', start[field]));
}

export function publishedAfter(published, request) {
	const sent = ['title', 'description', 'visibility', 'tags'].filter(field => field in request);
	return { ...published, ...Object.fromEntries(sent.map(field => [field, request[field]])) };
}
