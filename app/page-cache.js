export function cachedPage(cache, page, load) {
	if (cache[page] == null) {
		const request = load().then(result => result ?? Promise.reject('ERR_PAGE_FAILED'));
		cache[page] = request;
		request.catch(() => {
			if (cache[page] === request) delete cache[page];
		});
	}
	return cache[page];
}
