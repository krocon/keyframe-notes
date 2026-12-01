import {
  afterNextRender,
  ChangeDetectionStrategy,
  Component,
  ElementRef,
  input,
  output,
  viewChild,
} from '@angular/core';

/**
 * A modal dialog on the native `<dialog>` element: the browser brings the focus trap, the
 * backdrop, `Esc` and the return of the focus to where it was. Content is projected; the
 * buttons go into the slot `[actions]`.
 */
@Component({
  selector: 'app-modal',
  template: `
    <dialog #dialog class="modal" [attr.aria-labelledby]="titleId" (cancel)="onCancel($event)">
      <h2 [id]="titleId">{{ heading() }}</h2>
      <div class="body"><ng-content /></div>
      <div class="actions"><ng-content select="[actions]" /></div>
    </dialog>
  `,
  styleUrl: './modal.css',
  changeDetection: ChangeDetectionStrategy.OnPush,
})
export class Modal {
  private static next = 0;

  readonly heading = input.required<string>();
  /** `Esc` was pressed (the dialog stays open until its owner removes it). */
  readonly dismissed = output<void>();

  protected readonly titleId = `kn-modal-${Modal.next++}`;
  private readonly dialog = viewChild.required<ElementRef<HTMLDialogElement>>('dialog');

  constructor() {
    afterNextRender(() => {
      const d = this.dialog().nativeElement;
      if (typeof d.showModal === 'function') {
        d.showModal();
      } else {
        d.setAttribute('open', '');
      }
    });
  }

  protected onCancel(evt: Event): void {
    evt.preventDefault();
    this.dismissed.emit();
  }
}
