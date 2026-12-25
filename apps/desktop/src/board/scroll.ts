import { still } from './flip';

/** Brings a screen to the middle of the board. */
export function scrollToScreen(screen: number): void {
  const scroller = document.querySelector('.pages');
  const target = document.querySelector(`.page[data-screen="${screen}"]`);
  if (!scroller || !target) return;
  const [around, box] = [scroller.getBoundingClientRect(), target.getBoundingClientRect()];
  const left = scroller.scrollLeft + (box.left + box.width / 2) - (around.left + around.width / 2);
  scroller.scrollTo({ left, behavior: still() ? 'auto' : 'smooth' });
}

/** Shows a page of the open folder. */
export function scrollToPage(page: number): void {
  document.querySelectorAll('.folder-page')[page]?.scrollIntoView({ block: 'nearest', inline: 'center', behavior: still() ? 'auto' : 'smooth' });
}
