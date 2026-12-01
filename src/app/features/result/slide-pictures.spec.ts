import { afterEach, describe, expect, it, vi } from 'vitest';
import { SlidePictures } from './slide-pictures';

const img = () => document.createElement('img');

describe('SlidePictures', () => {
  afterEach(() => vi.useRealTimers());

  it('hands out the same element for the same address: a redraw loads nothing again', () => {
    const pictures = new SlidePictures();
    const create = vi.fn(img);

    const first = pictures.get('knslide://localhost/KNa', create);
    const again = pictures.get('knslide://localhost/KNa', create);

    expect(again).toBe(first);
    expect(first.getAttribute('src')).toBe('knslide://localhost/KNa');
    expect(create).toHaveBeenCalledTimes(1);
  });

  it('decodes before it paints and loads at once', () => {
    const el = new SlidePictures().get('knslide://localhost/KNa', img);

    expect(el.decoding).toBe('sync');
    expect(el.getAttribute('loading')).toBeNull();
  });

  it('keeps only the pictures drawn last', () => {
    const pictures = new SlidePictures(2);
    const a = pictures.get('a', img);
    pictures.get('b', img);
    pictures.get('a', img); // drawn again: now newer than b
    pictures.get('c', img); // b has to go

    expect(pictures.size).toBe(2);
    expect(pictures.get('a', img)).toBe(a);
    const create = vi.fn(img);
    pictures.get('b', create);
    expect(create).toHaveBeenCalledTimes(1);
  });

  it('forgets everything on clear', () => {
    const pictures = new SlidePictures();
    const a = pictures.get('a', img);
    pictures.clear();

    expect(pictures.size).toBe(0);
    expect(pictures.get('a', img)).not.toBe(a);
  });

  it('asks again for a picture that failed while it is shown, a few times only', () => {
    vi.useFakeTimers();
    const pictures = new SlidePictures();
    const el = pictures.get('a', img);
    document.body.append(el);
    const set = vi.spyOn(el, 'src', 'set');

    for (let i = 0; i < 5; i++) {
      el.dispatchEvent(new Event('error'));
      vi.runAllTimers();
    }

    expect(set).toHaveBeenCalledTimes(3);
    expect(set).toHaveBeenLastCalledWith('a');
    // it never came: the element is not kept – the next draw tries with a new one
    expect(pictures.get('a', img)).not.toBe(el);
    el.remove();
  });

  it('drops a failed picture that is not shown any more, so the next draw starts fresh', () => {
    vi.useFakeTimers();
    const pictures = new SlidePictures();
    const el = pictures.get('a', img); // never attached

    el.dispatchEvent(new Event('error'));
    vi.runAllTimers();

    expect(pictures.size).toBe(0);
    expect(pictures.get('a', img)).not.toBe(el);
  });
});
