import { switchLanguage } from './i18n.js';
import App from './App.svelte';
import { accessibilityClasses } from './accessibility.js';

const reducedMotion = window.matchMedia('(prefers-reduced-motion: reduce)');

window.applyAccessibility = function() {
	for (const [name, active] of Object.entries(accessibilityClasses(AppSettings, reducedMotion.matches))) {
		document.documentElement.classList.toggle(name, active);
	}
}
reducedMotion.addEventListener('change', window.applyAccessibility);

__GMPUBLISHER__(() => {
	if (AppSettings.language) switchLanguage(AppSettings.language);
	applyAccessibility();
	document.documentElement.dataset.game = AppData.game.id;
});

var app = new App({
	target: document.body
});

export default app;
