export const POLICY_VERSION = 1;

export const needsAcknowledgement = settings => settings.accepted_policy_version !== POLICY_VERSION;

export function policyBlocks(markdown) {
	return markdown.trim().split(/(?:\r?\n){2,}/).filter(block => !block.startsWith('# ')).map(block => {
		if (block.startsWith('## ')) return { heading: block.slice(3) };
		if (block.startsWith('- ')) return { items: block.split(/\r?\n/).map(line => line.slice(2)) };
		return { text: block };
	});
}
