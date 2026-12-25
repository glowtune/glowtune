// Our own icons for reminders: 24 x 24, one line weight. `words` bring one up by
// themselves while you type, with `color` (an index in COLORS, look.ts).
export type Icon = { name: string; svg: string; words: string[]; color: number };

const ALL: [string, string, string, number][] = [
  ["Bell", '<path d="M6 16v-5a6 6 0 0 1 12 0v5l1.600 2H4.400zM10 21h4"/>', "", 0],
  ["Clock", '<circle cx="12" cy="12" r="8.500"/><path d="M12 7.500V12l3 2"/>', "wait timer minute break bus train", 5],
  ["Star", '<path d="M12 3.500l2.600 5.500 6 .8-4.400 4.200 1.100 6L12 17.100 6.700 20l1.100-6-4.400-4.200 6-.8z"/>', "important goal win", 2],
  ["Heart", '<path d="M12 20S4 15.200 4 9.400A4.300 4.300 0 0 1 12 7a4.300 4.300 0 0 1 8 2.400C20 15.200 12 20 12 20z"/>', "love date anniversary wife husband girlfriend boyfriend", 7],
  ["Home", '<path d="M4 11.500l8-7 8 7M6.300 10v10h11.400V10M10 20v-5h4v5"/>', "home rent house clean room vacuum door", 5],
  ["Food", '<path d="M4.500 3v4.500a2.600 2.600 0 0 0 5.200 0V3M7.100 3v18M17.500 21V3c-2.700 1.600-3.700 5-3.700 9.500h3.700"/>', "pizza oven cook lunch dinner eat food rice pasta bake egg eggs breakfast roti dal", 1],
  ["Cup", '<path d="M5 9h12v5.500a5 5 0 0 1-5 5h-2a5 5 0 0 1-5-5zM17 11h1.300a2.400 2.400 0 0 1 0 4.800H17M9 3.500v2M13 3.500v2"/>', "tea coffee chai drink", 1],
  ["Water", '<path d="M12 3.500c4 4.500 6.300 7.600 6.300 10.700a6.300 6.300 0 0 1-12.600 0c0-3.100 2.300-6.200 6.300-10.700z"/>', "water shower bath plants", 4],
  ["Shopping", '<path d="M2.500 4H5l2.400 11.300h10L20 7.300H5.800"/><circle cx="8.800" cy="19.300" r="1.400"/><circle cx="16" cy="19.300" r="1.400"/>', "buy shop shopping groceries store milk order", 3],
  ["Pill", '<rect x="2.800" y="8" width="18.400" height="8" rx="4" transform="rotate(-45 12 12)"/><path d="M9.200 9.200l5.600 5.600"/>', "pill pills medicine meds vitamin vitamins doctor dentist", 0],
  ["Workout", '<path d="M3 10v4M6.500 7v10M17.500 7v10M21 10v4M6.500 12h11"/>', "gym workout lift training exercise run running push", 3],
  ["Pet", '<g fill="currentColor"><circle cx="5.800" cy="11" r="1.300"/><circle cx="9.500" cy="6.700" r="1.300"/><circle cx="14.500" cy="6.700" r="1.300"/><circle cx="18.200" cy="11" r="1.300"/><path d="M12 12.500c-2.400 0-4.600 2.700-4.600 4.700 0 1.700 1.500 2.100 2.700 1.700 1.200-.4 2.600-.4 3.800 0 1.200.4 2.700 0 2.700-1.700 0-2-2.200-4.700-4.600-4.700z"/></g>', "dog cat pet puppy kitten vet walk", 1],
  ["Study", '<path d="M12 5L2 10l10 5 10-5zM6 12.300V17c3 2.600 9 2.600 12 0v-4.700"/>', "study class exam school college homework lecture test quiz", 6],
  ["Read", '<path d="M12 6.300C10 4.700 7 4.300 4 4.300v13.600c3 0 6 .4 8 2 2-1.600 5-2 8-2V4.300c-3 0-6 .4-8 2zM12 6.300v13.600"/>', "read book chapter", 4],
  ["Write", '<path d="M4 20l1-4.500L16 4.500 19.500 8l-11 11zM13.500 7l3.500 3.500"/>', "write essay notes note journal sign paper", 2],
  ["Code", '<path d="M8 7l-5 5 5 5M16 7l5 5-5 5M13.500 5l-3 14"/>', "code coding program programming debug app website build", 5],
  ["Work", '<rect x="3" y="8" width="18" height="11.500" rx="2"/><path d="M9 8V5h6v3M3 13.300h18"/>', "work meeting job shift interview office boss client", 5],
  ["Phone", '<path d="M5.500 4H9l1.500 4.800-2.300 1.600a12 12 0 0 0 5.400 5.400l1.600-2.300L20 15v3.500c0 .8-.7 1.500-1.500 1.500C11 20 4 13 4 5.500 4 4.700 4.700 4 5.500 4z"/>', "call phone ring mom dad grandma text", 7],
  ["Mail", '<rect x="3" y="5" width="18" height="14" rx="2"/><path d="M3.500 7.200L12 13l8.500-5.800"/>', "mail email send reply letter package", 5],
  ["Video", '<rect x="2.500" y="6" width="13" height="12" rx="2"/><path d="M15.500 10.500l6-3v9l-6-3"/>', "video stream record movie show watch upload zoom", 0],
  ["Music", '<path d="M9 18V5.500l11-2V16"/><circle cx="6.500" cy="18" r="2.500"/><circle cx="17.500" cy="16" r="2.500"/>', "music song album concert practice guitar", 6],
  ["Game", '<path d="M7 7.500h10a5 5 0 0 1 4.800 6.200l-.7 2.800a2.300 2.300 0 0 1-4 .9L15 15H9l-2.100 2.400a2.300 2.300 0 0 1-4-.9l-.7-2.800A5 5 0 0 1 7 7.500zM7.500 9.800v3M6 11.300h3M16 11.300h.01"/>', "game play match raid", 6],
  ["Car", '<path d="M3.500 16.500v-4L6 6.500h12l2.500 6v4zM3.500 12.500h17"/><circle cx="7.500" cy="17" r="1.800"/><circle cx="16.500" cy="17" r="1.800"/>', "car drive pick pickup gas garage uber parking", 4],
  ["Trip", '<path d="M21 3.500L3 10.700l6.300 3.200 3.200 6.600zM21 3.500L9.300 13.900"/>', "flight trip airport travel fly leave passport", 4],
  ["Gift", '<path d="M3.500 7.500h17V11h-17zM5 11h14v9H5zM12 7.500V20M12 7.500C8.800 7.500 7 6.600 7 5s3-2.700 5 2.500C14 2.300 17 3.400 17 5s-1.800 2.500-5 2.500z"/>', "birthday gift present party christmas", 7],
  ["Money", '<rect x="2.500" y="6" width="19" height="12" rx="2"/><circle cx="12" cy="12" r="2.700"/><path d="M6 12h.01M18 12h.01"/>', "pay bill bills money bank card tax subscription", 3],
  ["Laundry", '<path d="M8.500 4L3 7.300l1.900 4L7 10.300V20h10v-9.700l2.100 1 1.900-4L15.500 4c-1 2.200-6 2.200-7 0z"/>', "laundry wash washer dryer clothes iron shirt", 5],
  ["Garden", '<path d="M6 18.500C3.800 10 10 4.500 20.500 4 21 14.500 15 20.700 6 18.500zM4 21c2-5 5.200-8.700 10-11"/>', "garden plant flowers lawn trash recycling", 3],
  ["Sun", '<circle cx="12" cy="12" r="4"/><path d="M12 2.800v2M12 19.200v2M2.800 12h2M19.200 12h2M5.500 5.500l1.400 1.400M17.100 17.100l1.400 1.400M18.500 5.500l-1.400 1.400M6.900 17.100l-1.400 1.400"/>', "wake morning up sunrise", 2],
  ["Sleep", '<path d="M3 5.500v14M3 15.500h18v4M21 15.500v-2a4 4 0 0 0-4-4h-6v6"/><circle cx="7" cy="11.800" r="1.900"/>', "sleep bed nap rest night", 6],
];

export const ICONS: Icon[] = ALL.map(([name, svg, words, color]) => ({ name, svg, words: words ? words.split(" ") : [], color }));
