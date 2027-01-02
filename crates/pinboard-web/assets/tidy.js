// Order among the loose notes. The server lays them down; only the page
// knows how high they are.
import { menu } from './ui.js';

const WAYS = [['grid', 'Nebeneinander', 'So, wie sie jetzt liegen, nur ordentlich', 'layout-grid'], ['color', 'Nach Farbe', null, 'palette'], ['tag', 'Nach Schlagwort', null, 'tag'], ['person', 'Nach Person', 'Nach der zuständigen', 'user'], ['due', 'Nach Fälligkeit', 'Das Dringendste zuerst', 'calendar-clock']];
const sizes = () => [...document.querySelectorAll('.pb-canvas > .pb-note')].map((e) => ({ note: Number(e.dataset.id), h: e.offsetHeight }));

/** Asks how. `args` narrows it down to an area or to some notes. */
export const ways = (board, act, args = {}) => WAYS.map(([by, text, sub, icon]) => ({ icon, text, sub, run: () => act('board_tidy', { board: board.id, by, sizes: sizes(), ...args }, 'Aufgeräumt') }));
export const tidyMenu = (anchor, board, act, args) => menu(anchor, [{ title: 'Freie Zettel aufräumen' }, ...ways(board, act, args)]);
