import {
  ChangeDetectionStrategy,
  Component,
  CUSTOM_ELEMENTS_SCHEMA,
  ElementRef,
  inject,
  InjectionToken,
  input,
  output,
  signal,
  viewChild,
} from '@angular/core';

/** Where the editor and its engine files are served from (angular.json → assets). */
export const EDITOR_URL = '/editlicious/editlicious-editor.js';

/**
 * Loads the custom element `<editlicious-editor>` once. The editor is not bundled: it is
 * loaded from its own folder, so it finds its worker and its WebAssembly engine next to
 * itself (they are looked up relative to the module). Tests replace the loader.
 */
export const EDITOR_LOADER = new InjectionToken<() => Promise<unknown>>('EDITOR_LOADER', {
  providedIn: 'root',
  factory: () => {
    let loading: Promise<unknown> | null = null;
    const url = EDITOR_URL;
    return () => (loading ??= import(/* @vite-ignore */ url));
  },
});

/** The part of the element this wrapper uses (see the package's `editlicious-editor.d.ts`). */
interface EditorElement extends HTMLElement {
  getValue(): Promise<string>;
}

/**
 * Every multi-line text of the app: Markdown artefacts to look at, the production rules to
 * edit. A thin wrapper around `<editlicious-editor>` – the only place that knows the element
 * (`CUSTOM_ELEMENTS_SCHEMA`). Colours come from our tokens (`scheme="none"`). The text is
 * set as a property, never as markup. Until the editor is loaded – and if it cannot be
 * loaded – a plain text area shows the same text.
 */
@Component({
  selector: 'app-text-view',
  schemas: [CUSTOM_ELEMENTS_SCHEMA],
  template: `
    @if (ready()) {
      <editlicious-editor
        #editor
        class="editor"
        scheme="none"
        line-numbers="off"
        word-wrap
        [attr.language]="language()"
        [attr.readonly]="readonly() ? '' : null"
        [attr.aria-label]="label()"
        [value]="value()"
        (ed-change)="changed()"
      ></editlicious-editor>
    } @else {
      <textarea
        class="editor plain"
        spellcheck="false"
        [attr.aria-label]="label()"
        [readOnly]="readonly()"
        [value]="value()"
        (input)="valueChange.emit($any($event.target).value)"
      ></textarea>
    }
  `,
  styleUrl: './text-view.css',
  changeDetection: ChangeDetectionStrategy.OnPush,
})
export class TextView {
  readonly value = input('');
  /** A grammar of the editor (`Markdown`), or none for plain text. */
  readonly language = input<string | null>('Markdown');
  readonly readonly = input(true);
  /** The accessible name of the field. */
  readonly label = input.required<string>();
  /** The text after an edit (only when not read-only). */
  readonly valueChange = output<string>();

  protected readonly ready = signal(false);
  private readonly editor = viewChild<ElementRef<EditorElement>>('editor');
  private pending = 0;

  constructor() {
    inject(EDITOR_LOADER)()
      .then(() => this.ready.set(true))
      // the text area stays
      .catch(() => this.ready.set(false));
  }

  /** The editor only says *that* the text changed – the text is fetched on demand. */
  protected async changed(): Promise<void> {
    const el = this.editor()?.nativeElement;
    if (!el || this.readonly()) {
      return;
    }
    const mine = ++this.pending;
    const text = await el.getValue();
    if (mine === this.pending) {
      this.valueChange.emit(text);
    }
  }
}
