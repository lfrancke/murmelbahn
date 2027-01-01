import { fitting } from '$lib/seo';
import type { Lang } from './lang';

const plural = (n: number, one: string, many: string) => (n === 1 ? one : many);

const en = {
  site: {
    defaultTitle: 'What can you build with your GraviTrax?',
    defaultDescription:
      'Find GraviTrax courses that fit your sets, have new ones made, or look up a code from the app. See each course in 3D with every piece it needs.',
    footer: 'Murmelbahn, an unofficial GraviTrax course index.',
    notAffiliated: 'Not affiliated with Ravensburger.',
    locale: 'en'
  },
  nav: {
    primary: 'Primary',
    skip: 'Skip to content',
    tabs: 'Main pages',
    courses: 'Courses',
    pieces: 'Pieces',
    sets: 'Sets',
    stats: 'Statistics',
    about: 'About',
    language: 'Language',
    build: 'Build',
    allSets: 'List',
    compare: 'Compare',
    table: 'Table',
    search: 'Search',
    api: 'API'
  },
  common: {
    overloaded:
      'A lot of people are here right now. This page tries again by itself in a few seconds.',
    pieces: (n: number) => `${n} ${plural(n, 'piece', 'pieces')}`,
    courses: (n: number) => `${n} ${plural(n, 'course', 'courses')}`,
    boxes: (n: number) => `${n} ${plural(n, 'set', 'sets')}`,
    plates: (n: number) => `${n} ${plural(n, 'plate', 'plates')}`,
    /** Height counted in large stackers, the unit builders stack. */
    stackersHigh: (n: number) => `${n} large ${plural(n, 'stacker', 'stackers')} high`,
    back: 'Back',
    next: 'Next',
    previous: 'Previous'
  },
  /** Sentences about one course, see `courseText`. */
  courseText: {
    lines: { pro: 'PRO', power: 'POWER', skytrax: 'SkyTrax' },
    size: (name: string, pieces: number, plates: number, height: number) =>
      `${name} is a GraviTrax course with ${pieces} ${plural(pieces, 'piece', 'pieces')}${plates ? ` on ${plates} base ${plural(plates, 'plate', 'plates')}` : ''}${height ? `, up to ${height} large ${plural(height, 'stacker', 'stackers')} high` : ''}.`,
    special: (pieces: string) => `Special pieces: ${pieces}.`,
    rare: (piece: string, n: number, total: number) =>
      `${piece} is a rare one, used in only ${n} of the ${total} courses here.`,
    starter: 'One Starter-Set is enough to build it.',
    needs: (lines: string) => `You need ${lines} pieces for it.`,
    basic: 'It takes no PRO, POWER or SkyTrax pieces.',
    description: (title: string, code: string, size: string, special: string) =>
      `GraviTrax course ${title ? `${title} (${code})` : code}: ${size}${special ? `, with ${special}` : ''}. In 3D, with parts list and building steps.`
  },
  search: {
    title: 'Search',
    pageTitle: 'Search GraviTrax courses, pieces and sets',
    description: 'Search all saved GraviTrax courses, every piece and every set by name or number.',
    label: 'Search courses, pieces and sets',
    placeholder: 'Code, course, piece or set',
    go: 'Search',
    ask: 'Type a course code, or the name of a course, a piece or a set.',
    found: (n: number, q: string) =>
      n === 0 ? `Nothing found for “${q}”.` : `${n} ${plural(n, 'result', 'results')} for “${q}”`,
    asCode: (code: string) => `Open ${code} as a course code`,
    noneText: 'Check the spelling, or look through the lists:',
    allCourses: (n: number) => `Show all ${n} courses`,
    unavailable: 'The courses could not be searched right now. Try again in a minute.'
  },
  home: {
    show: 'Show course',
    savedLink: (n: number) => `Browse all ${n} saved courses`,
    pathsLabel: 'What you can do here',
    good: 'Courses to start with',
    goodText: 'One Starter-Set is enough for each of them.',
    path2Title: 'Build it step by step',
    path2Text: 'Plates first, then each piece in order, with the stackers it stands on.',
    path4Title: 'Find a piece',
    path4Text: 'Pick a piece, say a Scoop or a Cannon, and see every course that uses it.',
    title: 'What can you build with your GraviTrax?',
    lead: (n: number | null) =>
      `Find out which of ${n ? `the ${n}` : 'the'} saved courses fit your sets, have new ones made, or look up a code and see the course run in 3D.`,
    choose: 'Choose my sets',
    continue: 'See what I can build',
    codeLabel: 'Have a course code from the app?',
    codeHint: 'If we do not know the code yet, we load the course and add it to the list.',
    path3Title: 'Find your next set',
    path3Text: 'See which set would let you build the most new courses.'
  },
  error: {
    notFound: 'Page not found',
    failed: 'That did not work',
    notFoundText: 'The track ends here. There is nothing at this address.',
    failedText: 'Something went wrong on our side. Please try again in a moment.',
    another: 'Look up another course',
    browse: 'Browse all courses',
    home: 'To the start page'
  },
  course: {
    code: 'Course code',
    edition: 'App version',
    editions: {
      ZiplineAdded2019: '2019',
      Pro2020: '2020 (PRO)',
      Power2022: '2022 (POWER)',
      LightStones2023: '2023',
      SkyTrax: 'SkyTrax'
    } as Record<string, string>,
    pieces: 'Pieces',
    saved: 'Saved',
    openApp: 'Open in the GraviTrax app',
    openAppShort: 'Open in app',
    buildIt: 'Build it',
    parts: 'Parts',
    model: 'Course model',
    buildTitle: 'Build it step by step',
    plan: 'Top view',
    planNote: 'With heights and rail lengths',
    partsNote: (n: number, short: number) =>
      `${n} ${plural(n, 'piece', 'pieces')}${short ? `, you are ${short} short` : ''}`,
    noParts: 'No pieces were counted for this course.',
    unknownPiece: 'Unknown piece',
    picture: (title: string) => `Picture of the course ${title}`,
    download: 'Download',
    csv: 'CSV for GraviSheet',
    json: 'JSON',
    dump: 'full dump',
    raw: 'raw file',
    notFound: (code: string) => `Course ${code} could not be found.`,
    tooManyLookups: (seconds: number) =>
      `You looked up many new course codes in a short time. Please try again in ${seconds} seconds.`,
    busy: (seconds: number) =>
      `The server is busy right now. Please try again in ${seconds} seconds.`,
    generatedLabel: (code: string) =>
      `${code} is the label of a generated course, not a course code from the GraviTrax app. Generated courses come back through the link you copied.`,
    pageTitle: (title: string, code: string) =>
      title === code
        ? `GraviTrax course ${code} with parts list and 3D view`
        : fitting(
            `${title} (${code}): GraviTrax course with parts list`,
            `${title} (${code}): GraviTrax course`
          ),
    description: (title: string, code: string) =>
      `The GraviTrax course ${title} (${code}) in 3D, with every piece you need and building instructions.`
  },
  print: {
    link: 'Print instructions',
    steps: 'Steps',
    title: (title: string) => `Building instructions: ${title}`,
    pageTitle: (title: string, code: string) =>
      title === code
        ? `GraviTrax building instructions for course ${code}`
        : `${title} (${code}): GraviTrax building instructions`,
    description: (title: string, code: string) =>
      `Printable building instructions for the GraviTrax course ${title} (${code}): the parts list and every build step with a picture.`,
    print: 'Print or save as PDF',
    preparing: (n: number, total: number) => `Preparing picture ${n} of ${total}…`,
    ready: (total: number) => `All ${total} steps are ready to print.`,
    noWebgl:
      'This browser cannot draw the 3D pictures. The steps below have the plan and the piece lists only.',
    back: 'Back to the course',
    step: (n: number, total: number) => `Step ${n} of ${total}`,
    take: 'Take',
    planOf: (n: number) => `Top view of step ${n} with the cells numbered`,
    check: 'Tick off what you have laid out.',
    centre: 'middle',
    noScene:
      'There is no model for this course, so there are no step pictures. The parts list is complete.',
    newPiece: 'New in this step, with its number in the list',
    oldPiece: 'Already built',
    heightKey: 'Stands on 3 large and 1 small stacker',
    railKey: 'Rail: short (S), medium (M) or long (L)',
    cellKey: 'Cell: column D, row 7',
    key: 'How to read the plans'
  },
  view: {
    aria: (title: string) =>
      `3D model of the course ${title}. Drag to move it, right-drag to turn, click and scroll or pinch with two fingers to zoom, twist them to turn.`,
    loading: 'Loading the 3D view',
    hintFine: 'Drag to move · right-drag to turn · click, then scroll to zoom',
    hintCoarse: 'Two fingers to move, zoom and turn',
    zoomHint: 'Click the model or hold Ctrl to zoom',
    perf: {
      title: 'Rendering',
      triangles: 'Triangles',
      calls: 'Draw calls',
      memory: 'Geometries / textures',
      canvas: 'Canvas',
      build: 'Model built in',
      frame: 'Frame time (mean / worst)',
      idle: 'idle, nothing moves'
    },
    onGround: 'On the ground',
    up: (n: number) => `${n} small ${plural(n, 'stacker', 'stackers')} up`,
    noWebgl: 'This browser cannot show 3D (WebGL is off). The plan below shows the layout.',
    marble: 'Marble',
    pause: 'Pause',
    roll: 'Roll',
    pauseAria: 'Pause the marble',
    rollAria: 'Roll the marble',
    restart: 'From start',
    restartAria: 'From start: roll the marble again',
    resetView: 'Reset view',
    marbles: 'Marbles',
    routeById: 'Route by piece id',
    listHint: 'Pick a marble to highlight its route in the model.',
    listHintFollow: 'Pick a marble to follow it. Pieces above it make way.',
    levels: 'Levels shown',
    levelOf: (n: number, of: number) => `Level ${n} of ${of}`,
    following: (n: number) => `Following marble ${n}`
  },
  route: {
    railEnd: 'A rail ends where no piece takes the marble.',
    fall: 'The marble falls through a piece with nothing below it.',
    loop: 'The marble goes round in a loop.',
    notModelled: (piece: string) => `The marble reaches the ${piece}, which is not modelled.`,
    nothingAttached: 'The marble leaves a piece where nothing is attached.',
    heightMismatch: 'The next piece sits at a height the marble cannot roll into.',
    tooSlow: 'The marble runs out of speed before it gets to the next piece.',
    restBeforeFinish: (piece: string) =>
      `The marble comes to rest in the ${piece} before reaching the finish.`,
    collision: (other: number) => `The marble runs into marble ${other} and both stop.`,
    stops: 'The marble stops here.',
    stopsAt: (piece: string) => `The marble stops at the ${piece}.`,
    noStart: 'No start piece in this course.',
    nothingAtStart: 'Nothing is attached to the start, so no marble can leave it.',
    noFinish: 'This course has no finish.',
    openEnd: (piece: string) =>
      `The marble leaves the ${piece} on a side where the course has nothing attached.`,
    railToNowhere: 'A rail leads to a spot without a piece.',
    nothingBelow: (piece: string) =>
      `The marble falls through the ${piece} and nothing is below it.`,
    marblesCollide: 'Two marbles run into each other and stop. The app stops them too.',
    stuckOnTrampoline: (piece: string) =>
      `The marble is too slow to climb on, rolls back onto the ${piece} and stays there. It does in the app too.`,
    cannonFired:
      'A marble reaches a Gauss cannon that has already fired. The app reloads it by itself, a real one fires only once.',
    waiting: (piece: string) =>
      `The marble waits in the ${piece} and rolls on when more marbles arrive. In our simulation too few get there.`,
    throwMisses: (piece: string) =>
      `The ${piece} throws the marble to a spot where no piece catches it.`,
    endless:
      'In our simulation the marble runs in an endless loop: a battery lift takes it back up.',
    /** For cards, where the full line is too long. */
    short: {
      one: 'Simulation: the marble finishes',
      all: (total: number) => `Simulation: ${total} of ${total} finish`,
      kept: 'Simulation: no marble gets lost',
      some: (n: number, total: number) =>
        `Simulation: ${n} of ${total} ${plural(n, 'finishes', 'finish')}`,
      ends: 'Simulation: the marble gets to the end'
    },
    oneFinishes: 'The marble reaches the finish in our simulation.',
    allFinish: (total: number) => `All ${total} marbles reach the finish in our simulation.`,
    noneLost: (total: number, finished: number) =>
      `In our simulation none of the ${total} marbles gets lost, ${finished} ${plural(finished, 'reaches', 'reach')} the finish.`,
    someFinish: (n: number, total: number, lost: number | null) =>
      `${n} of ${total} marbles ${plural(n, 'reaches', 'reach')} the finish in our simulation${lost ? `, ${lost} ${plural(lost, 'gets', 'get')} lost` : ''}.`,
    endsElsewhere: 'In our simulation the marble gets to where the course ends.',
    restsIn: (piece: string) =>
      `In our simulation the marble rolls to the ${piece} and stops there.`,
    lost: (reason: string) => `Our simulation loses the marble before the finish: ${reason}`,
    releasedBy: (piece: string) => `Released by the ${piece},`,
    releasedByUnknown: 'Released by the piece it waited in,',
    marbleN: (n: number) => `Marble ${n}`,
    reachesFinish: 'reaches the finish',
    reachFinish: (n: number) => `${n} marbles reach the finish`,
    setsFree: (piece: string) => `drops into the ${piece} and releases its marbles`,
    comesToRest: (piece: string) => `comes to rest in the ${piece}`,
    waitsIn: (piece: string) => `waits in the ${piece} for more marbles`,
    goesRound: 'runs in an endless loop, a battery lift takes it back up',
    losesHere: (reason: string) => `our simulation loses this marble here: ${reason}`,
    losesAt: (piece: string) => `our simulation loses this marble at the ${piece}`,
    doesNotMove: 'does not move',
    piece: 'piece'
  },
  steps: {
    platesTitle: 'Lay out the base plates',
    layerTitle: 'Clear layer on its pillars',
    upTo: (n: number) => `Up to ${n} ${plural(n, 'stacker', 'stackers')} high`,
    ground: 'On the base plates',
    basePlate: 'Base plate',
    smallStacker: 'Small stacker',
    largeStacker: 'Large stacker',
    stackerTower: 'Stacker tower',
    smallLayer: 'Small clear level',
    largeLayer: 'Large clear level',
    wall: 'Wall',
    balcony: 'Balcony',
    pillar: 'Pillar',
    shortRail: 'Short rail',
    mediumRail: 'Medium rail',
    longRail: 'Long rail',
    stack: (large: number, small: number) => {
      const parts = [];
      if (large) parts.push(`${large} large`);
      if (small) parts.push('1 small');
      return `${parts.join(' + ')} ${large + small === 1 ? 'stacker' : 'stackers'}`;
    },
    stackShort: (large: number, small: number) =>
      [large ? `${large}L` : '', small ? '1S' : ''].filter(Boolean).join('+'),
    onThePlate: 'the base plate',
    onTheLayer: 'the clear layer',
    onTheBalcony: 'the balcony',
    onThePiece: (piece: string) => `the ${piece}`,
    on: 'on',
    of: 'of',
    stageAria: (n: number) => `Course after build step ${n}`,
    stepLabel: 'Build step',
    stepOf: (n: number, total: number) => `Step ${n} of ${total}`,
    stepN: (n: number) => `Step ${n}`,
    topView: 'Top view after this step',
    partsForStep: 'Parts for this step',
    showAll: 'Show all steps as a list',
    hideAll: 'Hide the list of steps',
    newTab: '(opens in a new tab)',
    fullScreen: 'Full screen',
    card: (n: number) =>
      `${n} ${plural(n, 'step', 'steps')}. Each one shows in 3D what goes where, and you tick it off.`,
    onPillars: 'on its pillars',
    withBalconies: (n: number) => `with ${n} ${plural(n, 'balcony', 'balconies')}`,
    between: (a: string, b: string) => `from ${a} to ${b}`
  },
  mode: {
    open: 'Build now',
    resume: (step: number) => `Continue at step ${step}`,
    dialog: (title: string) => `Build ${title}`,
    close: 'Close',
    gatherTitle: 'Gather the parts',
    gatherLead: 'Optional. Tick what lies ready, or start right away.',
    start: 'Start building',
    backToStep: (step: number) => `Back to step ${step}`,
    parts: 'Parts',
    view3d: '3D',
    viewPlan: 'Top view',
    viewLabel: 'View',
    placed: (done: number, total: number) => `${done} of ${total} placed`,
    forStep: 'You need',
    stepShort: (n: number, total: number) => `${n} / ${total}`,
    finish: 'Finish',
    doneTitle: 'Everything in place',
    doneLead: 'Compare the course with the model once more, then press the starter.',
    left: (n: number) => `${n} ${plural(n, 'is', 'are')} not ticked off yet. Go to the first one:`,
    toStep: (n: number) => `Step ${n}`,
    roll: 'Roll the marbles in the model',
    again: 'Start over',
    findNext: 'Find the next course',
    about: (piece: string) => `About the piece ${piece}`,
    noModel: 'This browser cannot show the 3D model. The top view shows where the pieces go.'
  },
  plan: {
    title: 'Top view of the course',
    desc: (pieces: number, layers: number, rails: number) =>
      `${pieces} pieces on ${layers} plates and layers, ${rails} rails. Each tile shows the stackers it stands on.`,
    tileTitle: (name: string, level: number) => `${name}, ${level} small stackers up`,
    start: 'Start',
    track: 'Track',
    switch: 'Switch',
    action: 'Action',
    tunnel: 'Tunnel',
    skytrax: 'SkyTrax',
    finish: 'Finish',
    route: 'Marble route',
    note: 'Labels on tiles: stackers underneath (L large, S small). S, M, L on rails: rail length.',
    railShort: 'S',
    railMedium: 'M',
    railLong: 'L'
  },
  parts: {
    track: 'Track and action pieces',
    height: 'Height',
    plates: 'Plates and layers',
    rails: 'Rails',
    walls: 'Walls and balconies',
    connectors: 'Connectors'
  },
  can: {
    countBoxes: 'Count your sets',
    toSee: ' to see whether you can build this course.',
    yes: ['You can build it', ' with your sets.'],
    short: (n: number) => `With your sets you are ${n} ${plural(n, 'piece', 'pieces')} short:`,
    more: (n: number) => ` and ${n} more kinds of piece`,
    boxes: (n: number, fewest: boolean) =>
      n === 1
        ? 'One more set is enough:'
        : fewest
          ? `You need ${n} more sets, fewer are not enough:`
          : `These ${n} sets would be enough:`,
    notSold: 'maybe only second-hand',
    nowhere: (pieces: string) => `In none of the sets: ${pieces}.`
  },
  fit: {
    ask: 'Replace them with pieces I have',
    asking: 'Looking for replacements…',
    ready: 'With these swaps your pieces are enough:',
    partly: 'Some of the missing pieces can be replaced:',
    nothing:
      'We found no way to replace the missing pieces with yours and still have every marble arrive.',
    unchecked: 'We cannot check any swaps here: our simulation cannot run this course to the end.',
    becomes: 'becomes',
    steps: (n: number, list: string) => `(${plural(n, 'step', 'steps')} ${list})`,
    leaveOut: 'leave out',
    noMarble: 'no marble needs it',
    kinds: (n: number) => `Show ${n} kinds of swaps`,
    missing: (pieces: string, more: number) =>
      `Still missing: ${pieces}${more > 0 ? ` and ${more} more kinds of piece` : ''}.`,
    checked:
      'In our simulation the marbles go the same way as in the original. We have not built it on a table.',
    showOwn: 'Show this version below',
    showOriginal: 'Back to the original',
    shown: 'This is your version, with pieces swapped. The app only has the original.',
    busy: 'The server is busy. Try again in a few seconds.',
    tooMany: 'That was a lot in a short time. Try again in a minute.',
    failed: 'That did not work. Please try again later.'
  },
  sets: {
    title: 'Sets',
    lead: 'Every set known to the database and the pieces it contains.',
    tags: {
      classic: 'Classic',
      pro: 'PRO',
      power: 'POWER',
      skytrax: 'SkyTrax',
      movies: 'Movies'
    },
    tagAll: 'All',
    filter: 'Filter sets',
    find: 'Name or number on the box',
    owned: (sets: number, pieces: number) =>
      `You own ${sets} ${plural(sets, 'set', 'sets')} with ${pieces} pieces.`,
    toBuild: 'What can I build?',
    discontinued: 'Discontinued',
    noneFound: 'No set matches.',
    families: 'Set families',
    piece: 'Piece',
    count: 'Count',
    pageTitle: 'All GraviTrax sets and what is in them',
    description: 'Every GraviTrax set known to the database and the pieces it contains.',
    compare: 'Compare sets',
    compareLead: 'Pick two to four sets to see their pieces side by side.',
    comparePageTitle: 'Compare GraviTrax sets piece by piece',
    compareDescription: 'Compare the contents of two to four GraviTrax sets piece by piece.',
    comparePick: (n: number) => `Set ${n}`,
    compareNone: 'No set',
    compareMore: 'Pick another set to compare it with.',
    compareResult: (differ: number, all: number) =>
      differ === 0
        ? 'These sets contain the same pieces.'
        : `${differ} of ${all} kinds of pieces differ. The highest count is in bold.`,
    compareOnly: 'Only show differences',
    compareAbsent: 'none',
    table: 'All sets and pieces',
    tableLead: 'How many of each piece are in each set.',
    tablePageTitle: 'Table of all GraviTrax sets and their pieces',
    tableDescription:
      'One table with every GraviTrax set and every piece: how many of each piece are in each set.',
    tableLink: 'All sets in one table',
    tableCompare: 'Put two to four sets side by side',
    tableFamily: 'Set family',
    tableAllFamilies: 'All families',
    tableLine: 'Product line',
    tableAllLines: 'All lines',
    tableLines: { classic: 'Classic', pro: 'PRO', power: 'POWER', skytrax: 'SkyTrax' } as Record<
      string,
      string
    >,
    tableMine: 'Only my sets',
    tableEvery: 'Also pieces these sets do not have',
    tableShown: (sets: number, pieces: number) =>
      `${sets} ${plural(sets, 'set', 'sets')}, ${pieces} ${plural(pieces, 'kind', 'kinds')} of pieces`,
    tableFound: (n: number) => `${n} ${plural(n, 'piece', 'pieces')} found`,
    tableNoSets: 'No set matches this choice.',
    tableNoBoxes: 'You have not counted any sets yet.',
    tableCount: 'Count my sets',
    tableHave: 'You have',
    tableYouHave: (n: number) => `you have ${n}`,
    tableTotal: 'All pieces',
    tableInSets: (n: number) => `in ${n} ${plural(n, 'set', 'sets')}`,
    tableAbout: (name: string) => `About ${name}`,
    tableCsv: 'Save as CSV',
    tableView: 'View',
    tablePictures: 'With pictures',
    tableCompact: 'Compact',
    tableAsList: 'List',
    tableAsTable: 'Table',
    tableFilters: (n: number) => (n ? `Filters (${n})` : 'Filters'),
    categories: {
      'Starter sets': 'Starter and action sets',
      Extensions: 'Extensions',
      'Action pieces': 'Action pieces',
      Games: 'Games',
      'GraviTrax GO': 'GraviTrax GO',
      'Advent calendars': 'Advent calendars'
    } as Record<string, string>,
    yourBoxes: 'Your sets'
  },
  pieces: {
    title: 'Pieces',
    lead: (n: number) =>
      `What every GraviTrax piece does, which sets it comes in and which of the ${n} saved courses use it.`,
    find: 'Find a piece',
    jump: 'Groups',
    placeholder: 'Find a piece, for example Scoop',
    none: (q: string) => `No piece matches “${q}”.`,
    unavailable: 'The piece list is not available right now.',
    notFound: 'We do not know this piece.',
    description:
      'What every GraviTrax piece does, which sets it comes in and which courses use it.',
    pageTitle: 'All GraviTrax pieces: names, pictures and what they do',
    piecePageTitle: (name: string, explained: boolean) =>
      explained
        ? fitting(
            `GraviTrax ${name}: what it does and which sets have it`,
            `GraviTrax ${name}: what it does`
          )
        : fitting(
            `GraviTrax ${name}: the sets and courses that have it`,
            `GraviTrax ${name}: sets and courses`
          ),
    pieceDescription: (name: string) =>
      `The GraviTrax piece ${name}: which sets it comes in and which saved courses use it.`,
    groups: {
      ends: 'Start and finish',
      track: 'Track',
      action: 'Action',
      power: 'POWER',
      skytrax: 'SkyTrax',
      rails: 'Rails',
      height: 'Height',
      plates: 'Plates and layers',
      other: 'Other'
    } as Record<string, string>,
    picture: (name: string) => `Drawing of the ${name}`,
    variants: 'Versions',
    demo: 'What it does',
    demoNote: 'As in our simulation.',
    demoRing: 'The piece has the white ring.',
    unknown: 'Our simulation does not know this piece, so there is nothing to play here.',
    boxes: 'Sets it comes in',
    noBox: 'None of the sets we know has it.',
    allBoxes: (n: number) => `Show all ${n} sets`,
    have: (n: number) => (n > 0 ? `You have ${n} of these.` : 'None of your sets has this one.'),
    courses: 'Courses that use it',
    noCourse: 'No saved course uses this piece.',
    buildable: 'You can build it',
    times: (n: number) => `${n}×`,
    allCourses: (n: number) => `Show all ${n} courses`
  },
  stats: {
    title: 'Pieces and sizes of the saved courses',
    summary: (total: number, median: number) =>
      `${total} saved courses. A typical course has ${median} pieces.`,
    popular: 'Pieces in the most courses',
    biggest: 'Biggest courses',
    unavailable: 'The course statistics are not available right now.',
    pageTitle: 'GraviTrax statistics: most used pieces, biggest courses',
    description: 'Which GraviTrax pieces the saved courses use most, and the biggest courses.'
  },
  about: {
    title: 'About this site',
    builtBy: 'Built by',
    notAffiliated:
      'It is not affiliated with Ravensburger. Please do not contact Ravensburger about it.',
    openSource: 'open source',
    itIs: 'It is',
    issue: 'Bugs and ideas go into the issues on GitHub.',
    /** Text, link, text, link, text. */
    license: [
      'The code and the set data are open under the',
      'Apache License 2.0',
      ': whoever builds on them passes on the',
      'attribution',
      '.'
    ],
    see: 'See the',
    changelog: 'Changelog',
    whatsNew: 'for what is new.',
    alsoSee: 'Also see the',
    gravisheet: 'a spreadsheet version of this data.',
    contact: 'Contact',
    pageTitle: 'About Murmelbahn, a free GraviTrax site',
    description: 'About the Murmelbahn GraviTrax course index.',
    apiTitle: 'API',
    apiText:
      'The data behind this site is open. No key is needed, please go easy on the small server.',
    apiSets: 'every set and its pieces',
    apiBom: 'the parts list of a course',
    apiDump: 'the whole course',
    apiMore: 'All addresses'
  },
  build: {
    pageTitle: 'What can I build with my GraviTrax sets?',
    title: 'What can I build?',
    summary: (boxes: number, pieces: number) =>
      `${boxes} ${plural(boxes, 'set', 'sets')}, ${pieces} pieces`,
    find: 'Find a set',
    editBoxes: 'Change',
    showCourses: (n: number) => `Show ${n} ${plural(n, 'course', 'courses')}`,
    more: 'Show more',
    howMany: (name: string) => `How many of ${name}`,
    oneLess: (name: string) => `One less ${name}`,
    oneMore: (name: string) => `One more ${name}`,
    noMatch: (q: string) => `No set matches “${q}”.`,
    corrections: 'Lost or extra pieces',
    correctionsText:
      'Pick a piece and say whether you lost one or have an extra one. Plus and minus change the number.',
    correctionFor: (name: string) => `Correction for ${name}`,
    change: (n: number) => (n < 0 ? `${-n} lost` : n > 0 ? `${n} extra` : 'as in the set'),
    piece: 'Piece',
    choose: 'Choose a piece…',
    addLost: 'Lost one',
    addExtra: 'Have an extra one',
    clear: 'Clear',
    shareQr: 'QR code with your list',
    saveTitle: 'Save or share',
    saveText:
      'Your list is only in this browser. Save it if you do not want to count again. What you save is a copy: it does not change when your sets do.',
    saveLink: 'Your own link',
    saveLinkText:
      'It holds your whole list, with lost and extra pieces. Bookmark it, send it to yourself or scan the code with another device.',
    saveCopy: 'Copy link',
    saveCopied: 'Copied',
    saveFileTitle: 'As a file',
    saveFile: 'Save as file',
    loadFile: 'Load file',
    loadTitle: 'Already have a list?',
    loadText: 'Open the link you saved, or load the file here.',
    saveChanged: 'Your list has changed since you last saved it.',
    saveAgain: 'Save again',
    saveDismiss: 'Not now',
    shareSend: 'Send link',
    sharePrivacy: 'Your list is in the link itself. Nothing is stored on our server.',
    shareIncoming: 'A saved list',
    shareContains: (boxes: number, corrections: number) =>
      `It holds ${boxes} ${plural(boxes, 'set', 'sets')}${corrections ? ` and ${corrections} ${plural(corrections, 'correction', 'corrections')} for single pieces` : ''}.`,
    shareHave: (boxes: number) =>
      `This device already has ${boxes} ${plural(boxes, 'set', 'sets')}.`,
    shareTake: 'Use these sets',
    shareReplace: 'Replace my sets',
    shareAdd: 'Add to my sets',
    shareIgnore: 'Leave it',
    shareTaken: 'Done, the sets are on this device now.',
    shareSame: 'This device already has exactly these sets.',
    importError: 'There is no list of sets in this file.',
    courses: 'Courses',
    indexError: 'The course list could not be loaded. Try again in a minute.',
    loading: 'Loading the saved courses…',
    canBuild: (total: number) => `of ${total} saved courses you can build right now`,
    buildable: 'Buildable',
    almost: 'A few pieces short',
    nextBox: 'Next set',
    nothingYet:
      'None yet. Check the courses a few pieces short, or the set that would add the most courses.',
    uses: (n: number, sub: string, m: number, part: string) =>
      `Uses ${n}× ${sub} in place of ${m}× ${part}`,
    noneShort: (n: number) => `No course is up to ${n} pieces short.`,
    missing: 'Missing:',
    noNextBox: 'No single extra set makes another saved course buildable.',
    gained: (n: number) => `${n} more ${plural(n, 'course', 'courses')} buildable`,
    extraCopy: ', as an extra copy',
    lead: 'Count your sets. You see every saved course you can build, and you can have a new one made just for them.',
    boxes: 'My sets',
    first: 'Which sets do you have?',
    firstText: 'Press + for each one. Your list stays in this browser.',
    noscript:
      'Counting sets needs JavaScript, because your list stays in your browser. You can still look at all courses and sets.',
    lists: 'Which courses',
    show: 'Show them',
    makeNew: 'Make me a new one',
    all: 'Search and filter them',
    nextText: 'With one more of these sets you could build the most new courses.',
    boxSizes: { small: 'Small sets', large: 'Large sets' },
    description:
      'Enter the GraviTrax sets you own to see which saved courses you can build, which are a few pieces short, and to generate new ones.'
  },
  generate: {
    title: 'A new course from your sets',
    size: 'Size',
    sizes: {
      small: ['Small', 'about 20 track pieces, plus stackers'],
      medium: ['Medium', 'about 40 track pieces, plus stackers'],
      large: ['Large', 'up to 75 track pieces, as far as your stackers reach'],
      xl: ['Extra large', 'about 90 track pieces, needs several sets'],
      xxl: ['Huge', 'about 120 track pieces, needs a big collection']
    } as Record<string, [string, string]>,
    mustInclude: 'Must include',
    optional: '(optional)',
    pickText: 'Every suggestion has all the pieces you choose.',
    pickDone: 'Done',
    onlyMine: (owned: number, all: number) => `Only pieces in my sets (${owned} of ${all})`,
    notOwnedShort: 'not in your sets',
    workingBig: 'Generating a big course from your sets. This takes a few seconds…',
    generating: 'Generating…',
    again: 'Generate new ones',
    go: 'Generate',
    working: 'Generating courses from your sets…',
    olderVersion:
      'This link was made with an older version of the generator, so it now shows different courses.',
    truncated:
      'The generator ran out of time and stopped early. This link may show different courses next time.',
    noCourse:
      'No course passed the checks with these sets and pieces. Try a smaller size, fewer required pieces, or add a set.',
    suggestions: 'Suggestions',
    suggestion: (n: number) => `Suggestion ${n}`,
    generated: 'Generated course',
    labelNote:
      'Generated courses have no GraviTrax app code and are not uploaded anywhere. To come back to this one, keep the link: "Copy link" brings back exactly this course.',
    copied: 'Link copied',
    copy: 'Copy link',
    download: 'Download for the GraviTrax app',
    buildTitle: 'Build it step by step',
    parts: 'Parts',
    cannotPlace: (piece: string) => `The generator cannot place the ${piece}.`,
    notInStock: (piece: string) => `Your sets have no ${piece} to spare.`,
    busy: 'The generator is busy. Try again in a few seconds.',
    unreachable: 'The generator could not be reached. Try again in a moment.',
    failed: 'Something went wrong while generating.',
    badLink: 'This link does not hold a course.',
    lead: 'All its pieces are in your sets, and in our simulation every marble arrives.',
    requiredMissing: (pieces: string) =>
      `Not in your sets: ${pieces}. Add the set that has it, or drop it here.`,
    linkLead:
      'This course was made for the sets named in its link. The same link always leads back here.',
    ownTitle: 'What can you build?'
  },
  favourites: {
    one: 'Favourite',
    many: 'Favourites',
    mark: (title: string) => `Favourite: ${title}`,
    kept: 'Kept in this browser. See them under Courses, Favourites.',
    blocked: 'This browser does not let us store it, so it is gone when you leave.',
    stay: 'Your favourites stay in this browser. There is no account.',
    none: 'No favourites yet. The heart next to a course adds it here.',
    noMatch: 'None of your favourites matches these filters.',
    unlisted: 'Not in the list yet:'
  },
  collections: {
    one: 'Collection',
    title: 'Collections',
    lead: 'Courses that belong together, in the order they are meant to be built or seen.',
    link: 'Courses that belong together',
    pageTitle: 'Collections of GraviTrax courses',
    setTitle: (name: string) => `${name}: a collection of GraviTrax courses`,
    notFound: 'We do not know this collection.',
    filter: 'Filter these courses',
    place: (n: number, all: number) => `${n} of ${all}`,
    previous: 'Previous',
    next: 'Next',
    by: 'Course by',
    video: {
      youtube: 'Watch the real course on YouTube',
      facebook: 'Watch the real course on Facebook',
      instagram: 'Watch the real course on Instagram'
    }
  },
  courses: {
    title: 'All saved courses',
    lead: (n: number) =>
      `${n} courses. Narrow them down by size, plates and pieces, or show only the ones your sets can build.`,
    filters: 'Filters',
    active: 'active',
    q: 'Title or code',
    min: 'From pieces',
    max: 'To pieces',
    plates: 'At most base plates',
    piece: 'Uses the piece',
    anyPiece: 'Any piece',
    choosePieces: 'Choose pieces',
    pickTitle: 'Pieces in the course',
    pickText: 'Shows courses that use all of the pieces you choose.',
    pickNone: (q: string) => `No piece matches “${q}”.`,
    pickClear: 'Clear',
    pickClose: 'Close without changes',
    dropPiece: (piece: string) => `Without ${piece}`,
    show: (n: number) => `Show ${n} ${plural(n, 'course', 'courses')}`,
    showPlain: 'Show courses',
    needsJs: 'This needs JavaScript.',
    noBoxes: 'You have not counted your sets yet, so these are all courses.',
    complete: 'Only courses where a marble gets to the end in our simulation',
    any: 'Any',
    with: 'With',
    without: 'Without',
    mine: 'With your sets',
    all: 'All courses',
    buildable: 'Buildable',
    almost: (n: number) => `Up to ${n} pieces short`,
    countBoxes: 'Count your sets',
    toFilter: ' to filter by what you can build.',
    sort: 'Sort by',
    sortGood: 'Recommended',
    sortPieces: 'Most pieces',
    sortMissing: 'Fewest pieces missing',
    sortMissingNoBoxes: 'Fewest pieces missing (count your sets first)',
    sortHeight: 'Highest',
    sortNewest: 'Newest',
    sortTitle: 'Title',
    apply: 'Apply',
    clear: 'Clear filters',
    count: (n: number, filtered: boolean) =>
      `${n} ${plural(n, 'course', 'courses')}${filtered ? plural(n, ' matches', ' match') : ''}`,
    checking: 'Checking every course against your sets…',
    noMatch: 'No course matches these filters.',
    showAll: 'Show all courses',
    short: (n: number) => `${n} ${plural(n, 'piece', 'pieces')} short`,
    more: 'Show more',
    pages: 'Pages',
    pageOf: (n: number, total: number) => `Page ${n} of ${total}`,
    simNot: 'Our simulation cannot follow it',
    simStopsAt: (piece: string) => `Our simulation stops at the ${piece}`,
    why: 'Why it does not run',
    whyAny: 'Any reason',
    whyCourse: 'The course itself',
    whyModel: 'Our simulation',
    unavailable: 'The course list is not available right now.',
    pageTitle: 'GraviTrax course ideas: all saved courses with their code',
    description: 'Every saved GraviTrax course, filtered by size, plates, pieces and your sets.'
  }
};

export type Messages = typeof en;

const deStack = (large: number, small: number) => {
  const parts = [];
  if (large) parts.push(`${large} großen`);
  if (small) parts.push('1 kleinen');
  return `${parts.join(' + ')} ${large + small === 1 ? 'Höhenstein' : 'Höhensteinen'}`;
};

const de: Messages = {
  site: {
    defaultTitle: 'Was kannst du mit deinem GraviTrax bauen?',
    defaultDescription:
      'Finde GraviTrax-Bahnen, die zu deinen Sets passen, lass dir neue machen oder gib einen Code aus der App ein. Du siehst jede Bahn in 3D und mit allen Teilen.',
    footer: 'Murmelbahn, ein inoffizielles Verzeichnis von GraviTrax-Bahnen.',
    notAffiliated: 'Kein Angebot von Ravensburger.',
    locale: 'de'
  },
  nav: {
    primary: 'Hauptmenü',
    skip: 'Zum Inhalt springen',
    tabs: 'Hauptseiten',
    courses: 'Bahnen',
    pieces: 'Bauteile',
    sets: 'Sets',
    stats: 'Statistik',
    about: 'Über die Seite',
    language: 'Sprache',
    build: 'Bauen',
    allSets: 'Liste',
    compare: 'Vergleichen',
    table: 'Tabelle',
    search: 'Suchen',
    api: 'API'
  },
  common: {
    overloaded:
      'Gerade sind sehr viele Leute hier. Die Seite versucht es in ein paar Sekunden von selbst noch einmal.',
    pieces: (n) => `${n} ${plural(n, 'Teil', 'Teile')}`,
    courses: (n) => `${n} ${plural(n, 'Bahn', 'Bahnen')}`,
    boxes: (n) => `${n} ${plural(n, 'Set', 'Sets')}`,
    plates: (n) => `${n} ${plural(n, 'Grundplatte', 'Grundplatten')}`,
    stackersHigh: (n) => `${n} ${plural(n, 'großen Höhenstein', 'große Höhensteine')} hoch`,
    back: 'Zurück',
    next: 'Weiter',
    previous: 'Zurück'
  },
  courseText: {
    lines: { pro: 'PRO', power: 'POWER', skytrax: 'SkyTrax' },
    size: (name, pieces, plates, height) =>
      `${name} ist eine GraviTrax-Bahn mit ${pieces} ${plural(pieces, 'Teil', 'Teilen')}${plates ? ` auf ${plates} ${plural(plates, 'Grundplatte', 'Grundplatten')}` : ''}${height ? `, bis zu ${height} ${plural(height, 'großen Höhenstein', 'große Höhensteine')} hoch` : ''}.`,
    special: (pieces) => `Besondere Teile: ${pieces}.`,
    rare: (piece, n, total) =>
      `${piece} ist selten und kommt nur in ${n} der ${total} Bahnen hier vor.`,
    starter: 'Ein Starter-Set reicht dafür.',
    needs: (lines) => `Du brauchst dafür Teile aus ${lines}.`,
    basic: 'Teile aus PRO, POWER oder SkyTrax brauchst du dafür nicht.',
    description: (title, code, size, special) =>
      `GraviTrax-Bahn ${title ? `${title} (${code})` : code}: ${size}${special ? `, mit ${special}` : ''}. In 3D, mit Teileliste und Bauanleitung.`
  },
  search: {
    title: 'Suchen',
    pageTitle: 'GraviTrax-Bahnen, Teile und Sets suchen',
    description:
      'Durchsuche alle gespeicherten GraviTrax-Bahnen, alle Teile und alle Sets nach Name oder Nummer.',
    label: 'Bahnen, Teile und Sets suchen',
    placeholder: 'Code, Bahn, Teil oder Set',
    go: 'Suchen',
    ask: 'Gib einen Bahn-Code ein oder den Namen einer Bahn, eines Teils oder eines Sets.',
    found: (n, q) => (n === 0 ? `Nichts gefunden für „${q}“.` : `${n} Treffer für „${q}“`),
    asCode: (code) => `${code} als Bahn-Code öffnen`,
    noneText: 'Prüf die Schreibweise oder sieh dir die Listen an:',
    allCourses: (n) => `Alle ${n} Bahnen zeigen`,
    unavailable:
      'Die Bahnen lassen sich gerade nicht durchsuchen. Versuch es in einer Minute noch einmal.'
  },
  home: {
    show: 'Bahn zeigen',
    savedLink: (n: number) => `Alle ${n} gespeicherten Bahnen ansehen`,
    pathsLabel: 'Was du hier tun kannst',
    good: 'Bahnen für den Anfang',
    goodText: 'Für jede davon reicht ein Starter-Set.',
    path2Title: 'Schritt für Schritt bauen',
    path2Text:
      'Erst die Grundplatten, dann jedes Teil der Reihe nach, mit den Höhensteinen darunter.',
    path4Title: 'Ein Teil suchen',
    path4Text: 'Wähle ein Teil und sieh jede gespeicherte Bahn, die es benutzt.',
    title: 'Was kannst du mit deinem GraviTrax bauen?',
    lead: (n) =>
      `Finde heraus, welche der ${n ? `${n} ` : ''}gespeicherten Bahnen zu deinen Sets passen, lass dir neue machen oder gib einen Code ein und sieh die Bahn in 3D laufen.`,
    choose: 'Meine Sets wählen',
    continue: 'Zeigen, was ich bauen kann',
    codeLabel: 'Hast du einen Bahn-Code aus der App?',
    codeHint: 'Kennen wir den Code noch nicht, laden wir die Bahn und nehmen sie in die Liste auf.',
    path3Title: 'Das nächste Set finden',
    path3Text: 'Sieh, mit welchem Set du die meisten neuen Bahnen bauen kannst.'
  },
  error: {
    notFound: 'Seite nicht gefunden',
    failed: 'Das hat nicht geklappt',
    notFoundText: 'Hier ist die Schiene zu Ende. Unter dieser Adresse gibt es nichts.',
    failedText: 'Bei uns ist etwas schiefgegangen. Bitte versuch es gleich noch einmal.',
    another: 'Eine andere Bahn nachschlagen',
    browse: 'Alle Bahnen ansehen',
    home: 'Zur Startseite'
  },
  course: {
    code: 'Bahn-Code',
    edition: 'App-Version',
    editions: {
      ZiplineAdded2019: '2019',
      Pro2020: '2020 (PRO)',
      Power2022: '2022 (POWER)',
      LightStones2023: '2023',
      SkyTrax: 'SkyTrax'
    },
    pieces: 'Teile',
    saved: 'Gespeichert',
    openApp: 'In der GraviTrax-App öffnen',
    openAppShort: 'In App öffnen',
    buildIt: 'Bauen',
    parts: 'Teile',
    model: 'Modell der Bahn',
    buildTitle: 'Schritt für Schritt bauen',
    plan: 'Draufsicht',
    planNote: 'Mit Höhen und Schienenlängen',
    partsNote: (n, short) =>
      `${n} ${plural(n, 'Teil', 'Teile')}${short ? `, dir ${plural(short, 'fehlt', 'fehlen')} ${short}` : ''}`,
    noParts: 'Für diese Bahn wurden keine Teile gezählt.',
    unknownPiece: 'Unbekanntes Bauteil',
    picture: (title) => `Bild der Bahn ${title}`,
    download: 'Herunterladen',
    csv: 'CSV für GraviSheet',
    json: 'JSON',
    dump: 'vollständige Daten',
    raw: 'Originaldatei',
    notFound: (code) => `Die Bahn ${code} wurde nicht gefunden.`,
    tooManyLookups: (seconds) =>
      `Du hast in kurzer Zeit viele neue Bahn-Codes nachgeschlagen. Bitte versuch es in ${seconds} Sekunden noch einmal.`,
    busy: (seconds) =>
      `Der Server ist gerade ausgelastet. Bitte versuch es in ${seconds} Sekunden noch einmal.`,
    generatedLabel: (code) =>
      `${code} ist die Bezeichnung einer erzeugten Bahn, kein Bahn-Code aus der GraviTrax-App. Erzeugte Bahnen holst du über den Link zurück, den du kopiert hast.`,
    pageTitle: (title, code) =>
      title === code
        ? `GraviTrax-Bahn ${code} mit Teileliste und 3D-Ansicht`
        : fitting(
            `${title} (${code}): GraviTrax-Bahn mit Teileliste`,
            `${title} (${code}): GraviTrax-Bahn`
          ),
    description: (title, code) =>
      `Die GraviTrax-Bahn ${title} (${code}) in 3D, mit allen Teilen und einer Bauanleitung.`
  },
  print: {
    link: 'Anleitung drucken',
    steps: 'Schritte',
    title: (title) => `Bauanleitung: ${title}`,
    pageTitle: (title, code) =>
      title === code
        ? `GraviTrax-Bauanleitung für die Bahn ${code}`
        : `${title} (${code}): GraviTrax-Bauanleitung`,
    description: (title, code) =>
      `Bauanleitung zum Drucken für die GraviTrax-Bahn ${title} (${code}): Teileliste und jeder Bauschritt mit Bild.`,
    print: 'Drucken oder als PDF speichern',
    preparing: (n, total) => `Bild ${n} von ${total} wird vorbereitet…`,
    ready: (total) => `Alle ${total} Schritte sind druckbereit.`,
    noWebgl:
      'Dieser Browser kann die 3D-Bilder nicht zeichnen. Die Schritte unten haben nur die Draufsicht und die Teilelisten.',
    back: 'Zurück zur Bahn',
    step: (n, total) => `Schritt ${n} von ${total}`,
    take: 'Nimm',
    planOf: (n) => `Draufsicht zu Schritt ${n} mit nummerierten Feldern`,
    check: 'Hak ab, was bereitliegt.',
    centre: 'Mitte',
    noScene:
      'Für diese Bahn gibt es kein Modell, daher keine Bilder zu den Schritten. Die Teileliste ist vollständig.',
    newPiece: 'Neu in diesem Schritt, mit der Nummer aus der Liste',
    oldPiece: 'Steht schon',
    heightKey: 'Steht auf 3 großen und 1 kleinen Höhenstein',
    railKey: 'Schiene: kurz (K), mittel (M) oder lang (L)',
    cellKey: 'Feld: Spalte D, Reihe 7',
    key: 'So liest du die Pläne'
  },
  view: {
    aria: (title) =>
      `3D-Modell der Bahn ${title}. Ziehen verschiebt, mit der rechten Maustaste drehen, klicken und scrollen oder mit zwei Fingern zoomen und drehen.`,
    loading: '3D wird geladen',
    hintFine: 'Ziehen verschiebt · rechte Maustaste dreht · klicken, dann scrollen zum Zoomen',
    hintCoarse: 'Mit zwei Fingern verschieben, zoomen und drehen',
    zoomHint: 'Klick ins Modell oder halte Strg, um zu zoomen',
    perf: {
      title: 'Darstellung',
      triangles: 'Dreiecke',
      calls: 'Zeichenaufrufe',
      memory: 'Geometrien / Texturen',
      canvas: 'Zeichenfläche',
      build: 'Modell gebaut in',
      frame: 'Bildzeit (Mittel / schlechteste)',
      idle: 'Ruhe, nichts bewegt sich'
    },
    onGround: 'Auf dem Boden',
    up: (n) => `${n} kleine ${plural(n, 'Höhenstein', 'Höhensteine')} hoch`,
    noWebgl:
      'Dieser Browser kann kein 3D zeigen (WebGL ist aus). Die Draufsicht unten zeigt den Aufbau.',
    marble: 'Kugel',
    pause: 'Pause',
    roll: 'Rollen',
    pauseAria: 'Pause: Kugel anhalten',
    rollAria: 'Kugel rollen lassen',
    restart: 'Von vorn',
    restartAria: 'Von vorn: Kugel noch einmal rollen lassen',
    resetView: 'Ansicht zurücksetzen',
    marbles: 'Kugeln',
    routeById: 'Weg nach Bauteil-Nummer',
    listHint: 'Wähl eine Kugel, um ihren Weg im Modell hervorzuheben.',
    listHintFollow: 'Wähl eine Kugel, um ihr zu folgen. Teile über ihr machen Platz.',
    levels: 'Sichtbare Ebenen',
    levelOf: (n, of) => `Ebene ${n} von ${of}`,
    following: (n) => `Folgt Kugel ${n}`
  },
  route: {
    railEnd: 'Eine Schiene endet, wo kein Bauteil die Kugel aufnimmt.',
    fall: 'Die Kugel fällt durch ein Bauteil, unter dem nichts steht.',
    loop: 'Die Kugel dreht sich im Kreis.',
    notModelled: (piece) =>
      `Die Kugel erreicht den Baustein „${piece}“, der nicht nachgebildet ist.`,
    nothingAttached: 'Die Kugel verlässt ein Bauteil, an dem nichts angeschlossen ist.',
    heightMismatch: 'Das nächste Bauteil liegt auf einer Höhe, in die die Kugel nicht rollen kann.',
    tooSlow: 'Die Kugel wird zu langsam, bevor sie das nächste Bauteil erreicht.',
    restBeforeFinish: (piece) =>
      `Die Kugel bleibt im Baustein „${piece}“ liegen, bevor sie das Ziel erreicht.`,
    collision: (other) => `Die Kugel stößt mit Kugel ${other} zusammen, beide bleiben stehen.`,
    stops: 'Hier bleibt die Kugel stehen.',
    stopsAt: (piece) => `Die Kugel bleibt am Baustein „${piece}“ stehen.`,
    noStart: 'Diese Bahn hat keinen Start.',
    nothingAtStart: 'Am Start ist nichts angeschlossen, also kann keine Kugel losrollen.',
    noFinish: 'Diese Bahn hat kein Ziel.',
    openEnd: (piece) =>
      `Die Kugel verlässt den Baustein „${piece}“ an einer Seite, an der die Bahn nichts angeschlossen hat.`,
    railToNowhere: 'Eine Schiene führt an eine Stelle ohne Bauteil.',
    nothingBelow: (piece) => `Die Kugel fällt durch den Baustein „${piece}“, darunter ist nichts.`,
    marblesCollide: 'Zwei Kugeln stoßen zusammen und bleiben stehen. In der App ebenso.',
    stuckOnTrampoline: (piece) =>
      `Die Kugel schafft den Anstieg nicht, rollt zurück auf den Baustein „${piece}“ und bleibt dort liegen. In der App ebenso.`,
    cannonFired:
      'Eine Kugel erreicht eine Gauß-Kanone, die schon geschossen hat. Die App lädt sie von selbst nach, eine echte schießt nur einmal.',
    waiting: (piece) =>
      `Die Kugel wartet im Baustein „${piece}“ und rollt weiter, wenn mehr Kugeln ankommen. In unserer Simulation kommen dort zu wenige an.`,
    throwMisses: (piece) =>
      `Der Baustein „${piece}“ wirft die Kugel an eine Stelle, an der kein Bauteil sie auffängt.`,
    endless:
      'In unserer Simulation läuft die Kugel endlos im Kreis: ein Batterie-Lift bringt sie immer wieder nach oben.',
    short: {
      one: 'Simulation: Kugel im Ziel',
      all: (total) => `Simulation: ${total} von ${total} im Ziel`,
      kept: 'Simulation: keine Kugel geht verloren',
      some: (n, total) => `Simulation: ${n} von ${total} im Ziel`,
      ends: 'Simulation: Kugel kommt am Ende an'
    },
    oneFinishes: 'In unserer Simulation erreicht die Kugel das Ziel.',
    allFinish: (total) => `Alle ${total} Kugeln erreichen in unserer Simulation das Ziel.`,
    noneLost: (total, finished) =>
      `In unserer Simulation geht keine der ${total} Kugeln verloren, ${finished} ${plural(finished, 'erreicht', 'erreichen')} das Ziel.`,
    someFinish: (n, total, lost) =>
      `${n} von ${total} Kugeln ${plural(n, 'erreicht', 'erreichen')} in unserer Simulation das Ziel${lost ? `, ${lost} ${plural(lost, 'geht', 'gehen')} verloren` : ''}.`,
    endsElsewhere: 'In unserer Simulation kommt die Kugel dorthin, wo die Bahn endet.',
    restsIn: (piece) =>
      `In unserer Simulation rollt die Kugel bis in den Baustein „${piece}“ und bleibt dort liegen.`,
    lost: (reason) => `Unsere Simulation verliert die Kugel vor dem Ziel: ${reason}`,
    releasedBy: (piece) => `Vom Baustein „${piece}“ freigegeben:`,
    releasedByUnknown: 'Vom Bauteil freigegeben, in dem sie wartete:',
    marbleN: (n) => `Kugel ${n}`,
    reachesFinish: 'erreicht das Ziel',
    reachFinish: (n) => `${n} Kugeln erreichen das Ziel`,
    setsFree: (piece) => `fällt in den Baustein „${piece}“ und löst seine Kugeln aus`,
    comesToRest: (piece) => `bleibt im Baustein „${piece}“ liegen`,
    waitsIn: (piece) => `wartet im Baustein „${piece}“ auf weitere Kugeln`,
    goesRound: 'läuft endlos im Kreis, ein Batterie-Lift bringt sie wieder nach oben',
    losesHere: (reason) => `unsere Simulation verliert diese Kugel hier: ${reason}`,
    losesAt: (piece) => `unsere Simulation verliert diese Kugel am Baustein „${piece}“`,
    doesNotMove: 'bewegt sich nicht',
    piece: 'Bauteil'
  },
  steps: {
    platesTitle: 'Grundplatten auslegen',
    layerTitle: 'Transparente Ebene auf ihre Säulen setzen',
    upTo: (n) => `Bis zu ${n} ${plural(n, 'Höhenstein', 'Höhensteine')} hoch`,
    ground: 'Auf den Grundplatten',
    basePlate: 'Grundplatte',
    smallStacker: 'Höhenstein (klein)',
    largeStacker: 'Höhenstein (groß)',
    stackerTower: 'Turm',
    smallLayer: 'Transparente Ebene (klein)',
    largeLayer: 'Transparente Ebene (groß)',
    wall: 'Wand',
    balcony: 'Balkon',
    pillar: 'Säule',
    shortRail: 'Schiene kurz',
    mediumRail: 'Schiene mittel',
    longRail: 'Schiene lang',
    stack: deStack,
    stackShort: (large, small) =>
      [large ? `${large}G` : '', small ? '1K' : ''].filter(Boolean).join('+'),
    onThePlate: 'der Grundplatte',
    onTheLayer: 'der transparenten Ebene',
    onTheBalcony: 'dem Balkon',
    onThePiece: (piece) => `dem Baustein „${piece}“`,
    on: 'auf',
    of: 'aus',
    stageAria: (n) => `Bahn nach Bauschritt ${n}`,
    stepLabel: 'Bauschritt',
    stepOf: (n, total) => `Schritt ${n} von ${total}`,
    stepN: (n) => `Schritt ${n}`,
    topView: 'Draufsicht nach diesem Schritt',
    partsForStep: 'Teile für diesen Schritt',
    showAll: 'Alle Schritte als Liste zeigen',
    hideAll: 'Liste der Schritte ausblenden',
    newTab: '(öffnet einen neuen Tab)',
    fullScreen: 'Vollbild',
    card: (n) =>
      `${n} ${plural(n, 'Schritt', 'Schritte')}. Jeder zeigt dir in 3D, was wohin kommt, und du hakst es ab.`,
    onPillars: 'auf ihre Säulen',
    withBalconies: (n) => `mit ${n} ${plural(n, 'Balkon', 'Balkonen')}`,
    between: (a, b) => `von ${a} nach ${b}`
  },
  mode: {
    open: 'Jetzt bauen',
    resume: (step) => `Weiter bei Schritt ${step}`,
    dialog: (title) => `${title} bauen`,
    close: 'Schließen',
    gatherTitle: 'Teile zusammensuchen',
    gatherLead: 'Muss nicht sein. Hak ab, was bereitliegt, oder fang gleich an.',
    start: 'Losbauen',
    backToStep: (step) => `Zurück zu Schritt ${step}`,
    parts: 'Teile',
    view3d: '3D',
    viewPlan: 'Draufsicht',
    viewLabel: 'Ansicht',
    placed: (done, total) => `${done} von ${total} gesetzt`,
    forStep: 'Du brauchst',
    stepShort: (n, total) => `${n} / ${total}`,
    finish: 'Fertig',
    doneTitle: 'Alles steht',
    doneLead: 'Vergleich die Bahn noch einmal mit dem Modell, dann drück den Starter.',
    left: (n) => `${n} ${plural(n, 'ist', 'sind')} noch nicht abgehakt. Zum ersten:`,
    toStep: (n) => `Schritt ${n}`,
    roll: 'Kugeln im Modell rollen lassen',
    again: 'Von vorn beginnen',
    findNext: 'Nächste Bahn finden',
    about: (piece) => `Mehr zum Bauteil ${piece}`,
    noModel:
      'Dieser Browser kann das 3D-Modell nicht zeigen. Die Draufsicht zeigt, wohin die Teile kommen.'
  },
  plan: {
    title: 'Draufsicht der Bahn',
    desc: (pieces, layers, rails) =>
      `${pieces} Bauteile auf ${layers} Platten und Ebenen, ${rails} Schienen. Jedes Feld zeigt die Höhensteine darunter.`,
    tileTitle: (name, level) => `${name}, ${level} kleine Höhensteine hoch`,
    start: 'Start',
    track: 'Strecke',
    switch: 'Weiche',
    action: 'Action',
    tunnel: 'Tunnel',
    skytrax: 'SkyTrax',
    finish: 'Ziel',
    route: 'Weg der Kugel',
    note: 'Beschriftung der Felder: Höhensteine darunter (G groß, K klein). K, M, L an Schienen: Länge der Schiene.',
    railShort: 'K',
    railMedium: 'M',
    railLong: 'L'
  },
  parts: {
    track: 'Strecke und Action-Steine',
    height: 'Höhe',
    plates: 'Platten und Ebenen',
    rails: 'Schienen',
    walls: 'Wände und Balkone',
    connectors: 'Verbinder'
  },
  can: {
    countBoxes: 'Zähl deine Sets',
    toSee: ', um zu sehen, ob du diese Bahn bauen kannst.',
    yes: ['Baubar', ' mit deinen Sets.'],
    short: (n) =>
      `Mit deinen Sets ${plural(n, 'fehlt', 'fehlen')} dir ${n} ${plural(n, 'Teil', 'Teile')}:`,
    more: (n) => ` und ${n} weitere Bauteilarten`,
    boxes: (n, fewest) =>
      n === 1
        ? 'Ein Set mehr reicht:'
        : fewest
          ? `Du brauchst ${n} weitere Sets, mit weniger geht es nicht:`
          : `Diese ${n} Sets würden reichen:`,
    notSold: 'vielleicht nur gebraucht',
    nowhere: (pieces) => `In keinem Set: ${pieces}.`
  },
  fit: {
    ask: 'Durch meine Teile ersetzen',
    asking: 'Suche Ersatz…',
    ready: 'So getauscht reichen deine Teile:',
    partly: 'Ein Teil davon lässt sich ersetzen:',
    nothing:
      'Wir haben keinen Weg gefunden, die fehlenden Teile durch deine zu ersetzen, bei dem noch jede Kugel ankommt.',
    unchecked:
      'Hier können wir keinen Tausch prüfen: Unsere Simulation kann diese Bahn nicht zu Ende spielen.',
    becomes: 'wird zu',
    steps: (n, list) => `(${plural(n, 'Schritt', 'Schritte')} ${list})`,
    leaveOut: 'weglassen',
    noMarble: 'keine Kugel braucht es',
    kinds: (n) => `${n} Arten von Tausch zeigen`,
    missing: (pieces, more) =>
      `Es fehlen weiter: ${pieces}${more > 0 ? ` und ${more} weitere Arten von Teilen` : ''}.`,
    checked:
      'In unserer Simulation laufen die Kugeln denselben Weg wie im Original. Auf dem Tisch gebaut haben wir es nicht.',
    showOwn: 'Diese Fassung unten zeigen',
    showOriginal: 'Zurück zum Original',
    shown: 'Das ist deine Fassung mit getauschten Teilen. In der App gibt es nur das Original.',
    busy: 'Der Server ist beschäftigt. Versuch es in ein paar Sekunden noch einmal.',
    tooMany: 'Das war viel in kurzer Zeit. Versuch es in einer Minute noch einmal.',
    failed: 'Das hat nicht geklappt. Bitte versuch es später noch einmal.'
  },

  sets: {
    title: 'Sets',
    lead: 'Alle Sets, die wir kennen, und die Teile darin.',
    tags: {
      classic: 'Classic',
      pro: 'PRO',
      power: 'POWER',
      skytrax: 'SkyTrax',
      movies: 'Filme'
    },
    tagAll: 'Alle',
    filter: 'Sets filtern',
    find: 'Name oder Nummer auf der Packung',
    owned: (sets, pieces) => `Du hast ${sets} ${plural(sets, 'Set', 'Sets')} mit ${pieces} Teilen.`,
    toBuild: 'Was kann ich bauen?',
    discontinued: 'Nicht mehr im Handel',
    noneFound: 'Kein Set passt dazu.',
    families: 'Set-Familien',
    piece: 'Bauteil',
    count: 'Anzahl',
    pageTitle: 'Alle GraviTrax-Sets und was drin ist',
    description: 'Alle GraviTrax-Sets, die wir kennen, und die Teile darin.',
    compare: 'Sets vergleichen',
    compareLead: 'Wähl zwei bis vier Sets und sieh ihre Teile nebeneinander.',
    comparePageTitle: 'GraviTrax-Sets vergleichen, Teil für Teil',
    compareDescription: 'Vergleiche den Inhalt von zwei bis vier GraviTrax-Sets, Teil für Teil.',
    comparePick: (n) => `Set ${n}`,
    compareNone: 'Kein Set',
    compareMore: 'Wähl noch ein Set zum Vergleichen.',
    compareResult: (differ, all) =>
      differ === 0
        ? 'In diesen Sets stecken die gleichen Teile.'
        : `${differ} von ${all} Bauteilarten sind unterschiedlich. Die höchste Anzahl ist fett.`,
    compareOnly: 'Nur Unterschiede zeigen',
    compareAbsent: 'keins',
    table: 'Alle Sets und Teile',
    tableLead: 'Wie viele von jedem Teil in jedem Set stecken.',
    tablePageTitle: 'Tabelle aller GraviTrax-Sets und ihrer Teile',
    tableDescription:
      'Eine Tabelle mit allen GraviTrax-Sets und allen Teilen: wie viele von jedem Teil in jedem Set stecken.',
    tableLink: 'Alle Sets in einer Tabelle',
    tableCompare: 'Zwei bis vier Sets nebeneinander sehen',
    tableFamily: 'Set-Familie',
    tableAllFamilies: 'Alle Familien',
    tableLine: 'Produktlinie',
    tableAllLines: 'Alle Linien',
    tableLines: { classic: 'Classic', pro: 'PRO', power: 'POWER', skytrax: 'SkyTrax' },
    tableMine: 'Nur meine Sets',
    tableEvery: 'Auch Teile, die nicht in diesen Sets sind',
    tableShown: (sets, pieces) =>
      `${sets} ${plural(sets, 'Set', 'Sets')}, ${pieces} ${plural(pieces, 'Bauteilart', 'Bauteilarten')}`,
    tableFound: (n) => `${n} ${plural(n, 'Teil', 'Teile')} gefunden`,
    tableNoSets: 'Zu dieser Auswahl passt kein Set.',
    tableNoBoxes: 'Du hast noch keine Sets gezählt.',
    tableCount: 'Meine Sets zählen',
    tableHave: 'Du hast',
    tableYouHave: (n) => `du hast ${n}`,
    tableTotal: 'Alle Teile',
    tableInSets: (n) => `in ${n} ${plural(n, 'Set', 'Sets')}`,
    tableAbout: (name) => `Mehr zu ${name}`,
    tableCsv: 'Als CSV speichern',
    tableView: 'Ansicht',
    tablePictures: 'Mit Bildern',
    tableCompact: 'Kompakt',
    tableAsList: 'Liste',
    tableAsTable: 'Tabelle',
    tableFilters: (n) => (n ? `Filter (${n})` : 'Filter'),
    categories: {
      'Starter sets': 'Starter- und Action-Sets',
      Extensions: 'Erweiterungen',
      'Action pieces': 'Action-Steine',
      Games: 'Spiele',
      'GraviTrax GO': 'GraviTrax GO',
      'Advent calendars': 'Adventskalender'
    },
    yourBoxes: 'Deine Sets'
  },
  pieces: {
    title: 'Bauteile',
    lead: (n) =>
      `Was jedes GraviTrax-Bauteil macht, in welchen Sets es steckt und welche der ${n} gespeicherten Bahnen es verwenden.`,
    find: 'Bauteil suchen',
    jump: 'Gruppen',
    placeholder: 'Bauteil suchen, zum Beispiel Kaskade',
    none: (q) => `Kein Bauteil passt zu „${q}“.`,
    unavailable: 'Die Liste der Bauteile ist gerade nicht verfügbar.',
    notFound: 'Dieses Bauteil kennen wir nicht.',
    description:
      'Was jedes GraviTrax-Bauteil macht, in welchen Sets es steckt und welche Bahnen es verwenden.',
    pageTitle: 'Alle GraviTrax-Teile: Namen, Bilder und was sie machen',
    piecePageTitle: (name, explained) =>
      explained
        ? fitting(
            `GraviTrax ${name}: was es macht und in welchen Sets es ist`,
            `GraviTrax ${name}: Funktion und Sets`
          )
        : `GraviTrax ${name}: Sets und Bahnen`,
    pieceDescription: (name) =>
      `Das GraviTrax-Bauteil „${name}“: in welchen Sets es steckt und welche gespeicherten Bahnen es verwenden.`,
    groups: {
      ends: 'Start und Ziel',
      track: 'Strecke',
      action: 'Action',
      power: 'POWER',
      skytrax: 'SkyTrax',
      rails: 'Schienen',
      height: 'Höhe',
      plates: 'Platten und Ebenen',
      other: 'Sonstiges'
    },
    picture: (name) => `Zeichnung: ${name}`,
    variants: 'Varianten',
    demo: 'Was es macht',
    demoNote: 'So läuft es in unserer Simulation.',
    demoRing: 'Das Bauteil hat den weißen Ring.',
    unknown:
      'Dieses Bauteil kennt unsere Simulation nicht, deshalb gibt es hier nichts abzuspielen.',
    boxes: 'In diesen Sets steckt es',
    noBox: 'In keinem Set, den wir kennen.',
    allBoxes: (n) => `Alle ${n} Sets zeigen`,
    have: (n) => (n > 0 ? `Davon hast du ${n}.` : 'In deinen Sets ist keins davon.'),
    courses: 'Bahnen, die es verwenden',
    noCourse: 'Keine gespeicherte Bahn verwendet dieses Bauteil.',
    buildable: 'Kannst du bauen',
    times: (n) => `${n}×`,
    allCourses: (n) => `Alle ${n} Bahnen zeigen`
  },
  stats: {
    title: 'Bauteile und Größen der gespeicherten Bahnen',
    summary: (total: number, median: number) =>
      `${total} gespeicherte Bahnen. Eine typische Bahn hat ${median} Teile.`,
    popular: 'Bauteile in den meisten Bahnen',
    biggest: 'Die größten Bahnen',
    unavailable: 'Die Statistik ist gerade nicht verfügbar.',
    pageTitle: 'GraviTrax-Statistik: häufigste Teile, größte Bahnen',
    description:
      'Welche GraviTrax-Bauteile die gespeicherten Bahnen am häufigsten nutzen, und die größten Bahnen.'
  },
  about: {
    title: 'Über diese Seite',
    builtBy: 'Gebaut von',
    notAffiliated:
      'Die Seite hat nichts mit Ravensburger zu tun. Bitte wende dich wegen dieser Seite nicht an Ravensburger.',
    openSource: 'Open Source',
    itIs: 'Sie ist',
    issue: 'Fehler und Ideen bitte als Issue auf GitHub.',
    license: [
      'Code und Set-Daten stehen unter der',
      'Apache License 2.0',
      ': Wer darauf aufbaut, gibt den',
      'Urheberhinweis',
      ' weiter.'
    ],
    see: 'Was neu ist, steht im',
    changelog: 'Changelog',
    whatsNew: '.',
    alsoSee: 'Sieh dir auch das',
    gravisheet: 'an, eine Tabellenversion dieser Daten.',
    contact: 'Kontakt',
    pageTitle: 'Über Murmelbahn, die freie Seite zu GraviTrax',
    description: 'Über Murmelbahn, das Verzeichnis von GraviTrax-Bahnen.',
    apiTitle: 'API',
    apiText:
      'Die Daten hinter dieser Seite sind offen. Du brauchst keinen Schlüssel, aber geh bitte sparsam mit dem kleinen Server um.',
    apiSets: 'alle Sets und ihre Teile',
    apiBom: 'die Teileliste einer Bahn',
    apiDump: 'die ganze Bahn',
    apiMore: 'Alle Adressen'
  },
  build: {
    pageTitle: 'Was kann ich mit meinen GraviTrax-Sets bauen?',
    title: 'Was kann ich bauen?',
    summary: (boxes, pieces) => `${boxes} ${plural(boxes, 'Set', 'Sets')}, ${pieces} Teile`,
    find: 'Set suchen',
    editBoxes: 'Ändern',
    showCourses: (n) => `${n} ${plural(n, 'Bahn', 'Bahnen')} zeigen`,
    more: 'Mehr zeigen',
    howMany: (name) => `Wie viele ${name}`,
    oneLess: (name) => `${name}: eins weniger`,
    oneMore: (name) => `${name}: eins mehr`,
    noMatch: (q) => `Kein Set passt zu „${q}“.`,
    corrections: 'Verlorene oder zusätzliche Teile',
    correctionsText:
      'Wähl ein Teil und gib an, ob eins fehlt oder ob du eins extra hast. Mit Plus und Minus änderst du die Zahl.',
    correctionFor: (name) => `Anpassung für ${name}`,
    change: (n) => (n < 0 ? `${-n} verloren` : n > 0 ? `${n} extra` : 'wie im Set'),
    piece: 'Bauteil',
    choose: 'Bauteil wählen…',
    addLost: 'Eins verloren',
    addExtra: 'Eins extra',
    clear: 'Leeren',
    shareQr: 'QR-Code mit deiner Liste',
    saveTitle: 'Sichern oder teilen',
    saveText:
      'Deine Liste liegt nur in diesem Browser. Sichere sie, wenn du nicht noch einmal zählen willst. Was du sicherst, ist eine Kopie: Sie ändert sich nicht mit, wenn sich deine Sets ändern.',
    saveLink: 'Dein eigener Link',
    saveLinkText:
      'Darin steckt deine ganze Liste, auch verlorene und zusätzliche Teile. Speichere ihn als Lesezeichen, schick ihn dir selbst oder scanne den Code mit einem anderen Gerät.',
    saveCopy: 'Link kopieren',
    saveCopied: 'Kopiert',
    saveFileTitle: 'Als Datei',
    saveFile: 'Als Datei sichern',
    loadFile: 'Datei laden',
    loadTitle: 'Hast du schon eine Liste?',
    loadText: 'Öffne den Link, den du gesichert hast, oder lade hier die Datei.',
    saveChanged: 'Deine Liste hat sich geändert, seit du sie gesichert hast.',
    saveAgain: 'Neu sichern',
    saveDismiss: 'Nicht jetzt',
    shareSend: 'Link senden',
    sharePrivacy: 'Deine Liste steht im Link selbst. Auf unserem Server wird nichts gespeichert.',
    shareIncoming: 'Eine gesicherte Liste',
    shareContains: (boxes, corrections) =>
      `Darin stecken ${boxes} ${plural(boxes, 'Set', 'Sets')}${corrections ? ` und ${corrections} ${plural(corrections, 'Korrektur', 'Korrekturen')} für einzelne Teile` : ''}.`,
    shareHave: (boxes) =>
      `Auf diesem Gerät ${plural(boxes, 'ist', 'sind')} schon ${boxes} ${plural(boxes, 'Set', 'Sets')}.`,
    shareTake: 'Übernehmen',
    shareReplace: 'Meine Sets ersetzen',
    shareAdd: 'Zu meinen dazuzählen',
    shareIgnore: 'Nicht übernehmen',
    shareTaken: 'Fertig, die Sets sind jetzt auf diesem Gerät.',
    shareSame: 'Genau diese Sets sind auf diesem Gerät schon eingetragen.',
    importError: 'In dieser Datei ist keine Liste mit Sets.',
    courses: 'Bahnen',
    indexError:
      'Die Liste der Bahnen konnte nicht geladen werden. Versuch es in einer Minute noch einmal.',
    loading: 'Die gespeicherten Bahnen werden geladen…',
    canBuild: (total) => `von ${total} gespeicherten Bahnen kannst du jetzt bauen`,
    buildable: 'Baubar',
    almost: 'Wenige Teile fehlen',
    nextBox: 'Nächstes Set',
    nothingYet:
      'Noch keine. Sieh dir die Bahnen an, bei denen wenige Teile fehlen, oder welches Set am meisten bringt.',
    uses: (n, sub, m, part) => `Nimmt ${n}× ${sub} statt ${m}× ${part}`,
    noneShort: (n) => `Bei keiner Bahn fehlen höchstens ${n} Teile.`,
    missing: 'Es fehlen:',
    noNextBox: 'Kein einzelnes weiteres Set macht eine weitere Bahn baubar.',
    gained: (n) => `${n} ${plural(n, 'weitere Bahn', 'weitere Bahnen')} baubar`,
    extraCopy: ', als zweites Exemplar',
    lead: 'Zähl deine Sets. Du siehst jede gespeicherte Bahn, die du bauen kannst, und kannst dir eine neue machen lassen, die genau dazu passt.',
    boxes: 'Meine Sets',
    first: 'Welche Sets hast du?',
    firstText: 'Drück für jedes Set auf +. Deine Liste bleibt in diesem Browser.',
    noscript:
      'Zum Zählen der Sets ist JavaScript nötig, weil deine Liste in deinem Browser bleibt. Alle Bahnen und Sets kannst du trotzdem ansehen.',
    lists: 'Welche Bahnen',
    show: 'Zeigen',
    makeNew: 'Eine neue erzeugen',
    all: 'Durchsuchen und filtern',
    nextText: 'Mit einem dieser Sets kämen die meisten neuen Bahnen dazu.',
    boxSizes: { small: 'Kleine Sets', large: 'Große Sets' },
    description:
      'Gib an, welche GraviTrax-Sets du hast. Du siehst, welche gespeicherten Bahnen du bauen kannst und wo nur wenige Teile fehlen, und kannst neue erzeugen.'
  },
  generate: {
    title: 'Eine neue Bahn aus deinen Sets',
    size: 'Größe',
    sizes: {
      small: ['Klein', 'etwa 20 Streckenteile, dazu Höhensteine'],
      medium: ['Mittel', 'etwa 40 Streckenteile, dazu Höhensteine'],
      large: ['Groß', 'bis zu 75 Streckenteile, soweit deine Höhensteine reichen'],
      xl: ['Sehr groß', 'etwa 90 Streckenteile, braucht mehrere Sets'],
      xxl: ['Riesig', 'etwa 120 Streckenteile, braucht eine große Sammlung']
    },
    mustInclude: 'Muss enthalten',
    optional: '(optional)',
    pickText: 'In jedem Vorschlag kommen alle gewählten Teile vor.',
    pickDone: 'Fertig',
    onlyMine: (owned: number, all: number) => `Nur Teile aus meinen Sets (${owned} von ${all})`,
    notOwnedShort: 'nicht in deinen Sets',
    workingBig: 'Eine große Bahn aus deinen Sets wird erzeugt. Das dauert ein paar Sekunden…',
    generating: 'Wird erzeugt…',
    again: 'Neue erzeugen',
    go: 'Erzeugen',
    working: 'Bahnen aus deinen Sets werden erzeugt…',
    olderVersion:
      'Dieser Link stammt von einer älteren Version des Generators, deshalb zeigt er jetzt andere Bahnen.',
    truncated:
      'Dem Generator ist die Zeit ausgegangen, er hat früher aufgehört. Dieser Link kann beim nächsten Mal andere Bahnen zeigen.',
    noCourse:
      'Keine Bahn hat mit diesen Sets und Teilen die Prüfung bestanden. Versuch eine kleinere Größe, weniger Pflichtteile oder ein weiteres Set.',
    suggestions: 'Vorschläge',
    suggestion: (n) => `Vorschlag ${n}`,
    generated: 'Erzeugte Bahn',
    labelNote:
      'Erzeugte Bahnen haben keinen Code für die GraviTrax-App und werden nirgends hochgeladen. Um zu dieser Bahn zurückzukommen, heb den Link auf: „Link kopieren“ bringt genau diese Bahn zurück.',
    copied: 'Link kopiert',
    copy: 'Link kopieren',
    download: 'Für die GraviTrax-App herunterladen',
    buildTitle: 'Schritt für Schritt bauen',
    parts: 'Teile',
    cannotPlace: (piece) => `Der Generator kann den Baustein „${piece}“ nicht einbauen.`,
    notInStock: (piece) => `In deinen Sets ist kein Baustein „${piece}“ übrig.`,
    busy: 'Der Generator ist beschäftigt. Versuch es in ein paar Sekunden noch einmal.',
    unreachable: 'Der Generator ist nicht erreichbar. Versuch es gleich noch einmal.',
    failed: 'Beim Erzeugen ist etwas schiefgegangen.',
    badLink: 'Dieser Link enthält keine Bahn.',
    lead: 'Alle Teile dafür sind in deinen Sets, und in unserer Simulation kommt jede Kugel an.',
    requiredMissing: (pieces: string) =>
      `Nicht in deinen Sets: ${pieces}. Füg das Set mit diesem Teil hinzu oder wähl es hier ab.`,
    linkLead:
      'Diese Bahn wurde für die Sets gemacht, die im Link stehen. Derselbe Link führt immer hierher zurück.',
    ownTitle: 'Was kannst du bauen?'
  },
  favourites: {
    one: 'Favorit',
    many: 'Favoriten',
    mark: (title) => `Favorit: ${title}`,
    kept: 'In diesem Browser gemerkt. Du findest sie unter Bahnen, Favoriten.',
    blocked: 'Dieser Browser lässt uns nichts speichern. Beim Verlassen der Seite ist es weg.',
    stay: 'Deine Favoriten bleiben in diesem Browser, ganz ohne Konto.',
    none: 'Noch keine Favoriten. Mit dem Herz an einer Bahn kommt sie hierher.',
    noMatch: 'Keiner deiner Favoriten passt zu diesen Filtern.',
    unlisted: 'Noch nicht in der Liste:'
  },
  collections: {
    one: 'Sammlung',
    title: 'Sammlungen',
    lead: 'Bahnen, die zusammengehören, in der gedachten Reihenfolge.',
    link: 'Bahnen, die zusammengehören',
    pageTitle: 'Sammlungen von GraviTrax-Bahnen',
    setTitle: (name) => `${name}: eine Sammlung von GraviTrax-Bahnen`,
    notFound: 'Diese Sammlung kennen wir nicht.',
    filter: 'Diese Bahnen filtern',
    place: (n, all) => `${n} von ${all}`,
    previous: 'Vorige',
    next: 'Nächste',
    by: 'Bahn von',
    video: {
      youtube: 'Die echte Bahn auf YouTube ansehen',
      facebook: 'Die echte Bahn auf Facebook ansehen',
      instagram: 'Die echte Bahn auf Instagram ansehen'
    }
  },
  courses: {
    title: 'Alle gespeicherten Bahnen',
    lead: (n) =>
      `${n} Bahnen. Grenze sie nach Größe, Grundplatten und Bauteilen ein, oder zeig nur die, die du mit deinen Sets bauen kannst.`,
    filters: 'Filter',
    active: 'aktiv',
    q: 'Titel oder Code',
    min: 'Ab Teilen',
    max: 'Bis Teilen',
    plates: 'Höchstens Grundplatten',
    piece: 'Mit dem Bauteil',
    anyPiece: 'Beliebiges Bauteil',
    choosePieces: 'Teile wählen',
    pickTitle: 'Teile in der Bahn',
    pickText: 'Zeigt Bahnen, in denen alle gewählten Teile vorkommen.',
    pickNone: (q) => `Kein Bauteil passt zu „${q}“.`,
    pickClear: 'Leeren',
    pickClose: 'Schließen, ohne zu ändern',
    dropPiece: (piece) => `Ohne ${piece}`,
    show: (n) => `${n} ${plural(n, 'Bahn', 'Bahnen')} zeigen`,
    showPlain: 'Bahnen zeigen',
    needsJs: 'Dafür ist JavaScript nötig.',
    noBoxes: 'Du hast deine Sets noch nicht gezählt, deshalb stehen hier alle Bahnen.',
    complete: 'Nur Bahnen, in denen in unserer Simulation eine Kugel bis zum Ende kommt',
    any: 'Egal',
    with: 'Mit',
    without: 'Ohne',
    mine: 'Mit deinen Sets',
    all: 'Alle Bahnen',
    buildable: 'Baubar',
    almost: (n) => `Höchstens ${n} Teile fehlen`,
    countBoxes: 'Zähl deine Sets',
    toFilter: ', um nach dem zu filtern, was du bauen kannst.',
    sort: 'Sortieren nach',
    sortGood: 'Empfohlen',
    sortPieces: 'Meiste Teile',
    sortMissing: 'Wenigste fehlende Teile',
    sortMissingNoBoxes: 'Wenigste fehlende Teile (zähl erst deine Sets)',
    sortHeight: 'Höchste',
    sortNewest: 'Neueste',
    sortTitle: 'Titel',
    apply: 'Anwenden',
    clear: 'Filter zurücksetzen',
    count: (n, filtered) =>
      `${n} ${plural(n, 'Bahn', 'Bahnen')}${filtered ? plural(n, ' passt', ' passen') : ''}`,
    checking: 'Jede Bahn wird mit deinen Sets verglichen…',
    noMatch: 'Keine Bahn passt zu diesen Filtern.',
    showAll: 'Alle Bahnen zeigen',
    short: (n) => `${n} ${plural(n, 'Teil fehlt', 'Teile fehlen')}`,
    more: 'Mehr zeigen',
    pages: 'Seiten',
    pageOf: (n, total) => `Seite ${n} von ${total}`,
    simNot: 'Unsere Simulation kann sie nicht verfolgen',
    simStopsAt: (piece) => `Unsere Simulation bleibt am Baustein „${piece}“ stehen`,
    why: 'Warum sie nicht durchläuft',
    whyAny: 'Egal',
    whyCourse: 'Die Bahn selbst',
    whyModel: 'Unsere Simulation',
    unavailable: 'Die Liste der Bahnen ist gerade nicht verfügbar.',
    pageTitle: 'GraviTrax-Ideen: alle gespeicherten Bahnen mit Code',
    description:
      'Alle gespeicherten GraviTrax-Bahnen, gefiltert nach Größe, Grundplatten, Bauteilen und deinen Sets.'
  }
};

const MESSAGES: Record<Lang, Messages> = { en, de };

export function t(lang: Lang | undefined): Messages {
  return MESSAGES[lang ?? 'en'] ?? en;
}

export const allMessages = MESSAGES;
