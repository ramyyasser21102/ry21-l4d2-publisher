export function accessibilityClasses(settings, systemReducesMotion) {
	return {
		'color-blind': !!settings.color_blind,
		'reduce-motion': !!settings.reduce_motion || systemReducesMotion,
	};
}
