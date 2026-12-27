// All that the page carries of the telemetry while it is off: one comparison when something on the page has changed.
import type { App } from '../contracts';
import type { Controls } from '../interaction/controls';
import type { Telemetry } from '.';

type Load = () => Promise<Pick<typeof import('.'), 'createTelemetry'>>;

/** Returns what is to be called after every change of the controls. */
export function telemetrySwitch(app: App, controls: Controls, root: HTMLElement, load: Load = () => import('.')): () => void {
  let panel: Telemetry | null = null;
  let coming = false;
  return () => {
    if (!controls.telemetry) {
      panel?.close();
      panel = null;
      return;
    }
    if (panel) panel.changed();
    else if (!coming) {
      coming = true;
      load().then(({ createTelemetry }) => {
        // Switched off again meanwhile.
        if (controls.telemetry) panel = createTelemetry(app, controls, root);
      }, (error: unknown) => {
        console.error(error);
        controls.setTelemetry(false);
        controls.say('Telemetry could not be loaded.');
      }).finally(() => { coming = false; });
    }
  };
}
