/**
 * What every piece in the box is and does, for the piece pages. Statements
 * about marbles follow the flow model's data. Where that data has no answer
 * the text says nothing.
 */

export type PieceGroup =
  'ends' | 'track' | 'action' | 'power' | 'skytrax' | 'rails' | 'height' | 'plates' | 'other';

export const GROUPS: PieceGroup[] = [
  'ends',
  'track',
  'action',
  'power',
  'skytrax',
  'rails',
  'height',
  'plates',
  'other'
];

type Both = [en: string, de: string];

export interface PieceVariant {
  /** Tile or rail kind, the name of its demo and picture. */
  kind: string;
  /** What sets this variant apart, for a piece with several. */
  name?: Both;
}

export interface PieceInfo {
  /**
   * Physical parts this page is about. The first one names the page and is
   * the one counted in courses and boxes.
   */
  parts: string[];
  group: PieceGroup;
  /** Name of the page when the first part's own name does not fit. */
  title?: Both;
  variants: PieceVariant[];
  text?: Both;
  /** The simulation stops marbles at this piece. */
  unknown?: boolean;
}

const LEFT_RIGHT = (l: string, r: string): PieceVariant[] => [
  { kind: l, name: ['Left', 'Links'] },
  { kind: r, name: ['Right', 'Rechts'] }
];

const one = (
  part: string,
  group: PieceGroup,
  kind: string | null,
  en?: string,
  de?: string
): PieceInfo => ({
  parts: [part],
  group,
  variants: kind ? [{ kind }] : [],
  ...(en && de ? { text: [en, de] as Both } : {})
});

const curves = (part: string, en: string, de: string) => one(part, 'track', part, en, de);

export const PIECES: PieceInfo[] = [
  // Start and finish
  one(
    'Starter',
    'ends',
    'Starter',
    'The usual start. It holds one marble behind each of its three gates, and pressing it lets all of them go at once.',
    'Der normale Start. Hinter jedem der drei Tore liegt eine Kugel. Wenn du ihn drückst, rollen alle gleichzeitig los.'
  ),
  one(
    'Spinner',
    'ends',
    'Spinner',
    'A start with six ways out. All its marbles leave at the same moment, so only load the sides that lead somewhere.',
    'Ein Start mit sechs Ausgängen. Alle Kugeln rollen gleichzeitig los. Belade also nur die Seiten, an denen es weitergeht.'
  ),
  one(
    'DomeStarter',
    'power',
    'DomeStarter',
    'A POWER start with one way out. It lets its marbles go one after another.',
    'Ein POWER-Start mit einem Ausgang. Er lässt seine Kugeln nacheinander los.'
  ),
  one(
    'GoalBasin',
    'ends',
    'GoalBasin',
    'A finish. Marbles roll in through three sides, and it also keeps marbles that drop in from above.',
    'Ein Ziel. Kugeln rollen durch drei Seiten hinein. Es fängt auch Kugeln, die von oben hineinfallen.'
  ),
  one(
    'GoalRail',
    'ends',
    'GoalRail',
    'A finish with one way in, for the end of a track.',
    'Ein Ziel mit einem Eingang für das Ende einer Bahn.'
  ),

  // Track
  curves(
    'Curve',
    'Two separate curves on one tile: a wide one and a tight one. Two marbles can use it side by side.',
    'Zwei getrennte Kurven auf einem Stein: eine weite und eine enge. Zwei Kugeln passen nebeneinander durch.'
  ),
  curves(
    'Cross',
    'Two straight lanes that cross. Both work in both directions, but two marbles arriving together will hit each other.',
    'Zwei gerade Bahnen, die sich kreuzen. Beide gehen in beide Richtungen. Kommen zwei Kugeln gleichzeitig, stoßen sie zusammen.'
  ),
  {
    ...curves(
      'ThreeWay',
      'Three ways in, one way out. Use it to bring tracks back together.',
      'Drei Eingänge, ein Ausgang. Damit führst du Bahnen wieder zusammen.'
    ),
    variants: [{ kind: 'Threeway' }]
  },
  curves(
    'TwoWay',
    'Joins two tracks into one. Coming from the single side, a marble can take either way. A switch insert turns it into a switch.',
    'Führt zwei Bahnen zu einer zusammen. Von der einzelnen Seite aus kann die Kugel beide Wege nehmen. Mit dem Weicheneinsatz wird daraus eine Weiche.'
  ),
  {
    parts: ['SwitchInsert'],
    group: 'track',
    title: ['Switch', 'Weiche'],
    variants: LEFT_RIGHT('SwitchLeft', 'SwitchRight'),
    text: [
      'Sends marbles left and right in turn: each one flips the lever for the next. It is a small insert that sits in a 2 Way tile, and you choose where the first marble goes.',
      'Schickt die Kugeln abwechselnd nach links und rechts: Jede stellt den Hebel für die nächste um. Der kleine Einsatz sitzt in einem 2-Way-Stein. Wohin die erste Kugel rollt, stellst du ein.'
    ]
  },
  curves(
    'CurveCrossing',
    'One tight curve and two crossing curves on one tile, so three tracks fit through one cell.',
    'Eine enge Kurve und zwei Kurven, die sich kreuzen. So passen drei Bahnen durch ein Feld.'
  ),
  curves(
    'StraightCurveCrossing',
    'A straight lane crossed by a wide curve.',
    'Eine gerade Bahn, die eine weite Kurve kreuzt.'
  ),
  curves(
    'DoubleSmallCurve',
    'Two tight curves with a straight lane between them.',
    'Zwei enge Kurven mit einer geraden Bahn dazwischen.'
  ),
  curves(
    'TripleSmallCurve',
    'Three tight curves on one tile, each joining two neighbouring sides.',
    'Drei enge Kurven auf einem Stein. Jede verbindet zwei benachbarte Seiten.'
  ),
  curves(
    'DoubleBigCurve',
    'Two wide curves that do not touch.',
    'Zwei weite Kurven, die sich nicht berühren.'
  ),
  curves(
    'MultiJunction',
    'Three straight lanes that all cross in the middle.',
    'Drei gerade Bahnen, die sich alle in der Mitte kreuzen.'
  ),
  curves(
    'RibbonCurve',
    'Winds the marble around on one tile and lets it out right next to where it came in.',
    'Führt die Kugel auf einem Stein im Bogen herum. Sie kommt direkt neben dem Eingang wieder heraus.'
  ),
  curves(
    'FlexibleTwoInOneA',
    'Two tracks join here. A second lane passes through beside them.',
    'Hier kommen zwei Bahnen zusammen. Daneben führt eine zweite Bahn vorbei.'
  ),
  curves(
    'FlexibleTwoInOneB',
    'A straight lane that another track joins at each end.',
    'Eine gerade Bahn, in die an jedem Ende noch eine Bahn einmündet.'
  ),
  curves(
    'TwoInOneSmallCurveA',
    'Joins two tracks into one and has a separate tight curve beside them.',
    'Führt zwei Bahnen zu einer zusammen. Daneben liegt noch eine enge Kurve für sich.'
  ),
  curves(
    'TwoInOneSmallCurveB',
    'The mirrored version of A: two tracks join into one, with a separate tight curve beside them.',
    'Das Gegenstück zu A: Zwei Bahnen werden zu einer, daneben liegt eine enge Kurve für sich.'
  ),
  {
    ...curves(
      'TwoEntranceFunnel',
      'Two ways in. The marble drops through the middle, so the piece that takes it has to stand below in the same cell.',
      'Zwei Eingänge. Die Kugel fällt durch die Mitte. Der Stein, der sie auffängt, muss im selben Feld darunter stehen.'
    ),
    variants: [{ kind: 'Spiral' }]
  },
  curves(
    'ThreeEntranceFunnel',
    'Three ways in. The marble drops through the middle, so the piece that takes it has to stand below in the same cell.',
    'Drei Eingänge. Die Kugel fällt durch die Mitte. Der Stein, der sie auffängt, muss im selben Feld darunter stehen.'
  ),
  {
    parts: ['SpiralBase', 'SpiralEntrance', 'SpiralCurve'],
    group: 'track',
    title: ['Spiral', 'Spirale'],
    variants: [
      { kind: 'ScrewSmall', name: ['Small', 'Klein'] },
      { kind: 'ScrewMedium', name: ['Medium', 'Mittel'] },
      { kind: 'ScrewLarge', name: ['Large', 'Groß'] }
    ],
    text: [
      'Takes the marble down in turns on a single cell. It is a base, an entrance and curves in between: none for the small one, 5 for the medium and 12 for the large.',
      'Bringt die Kugel auf einem einzigen Feld in Windungen nach unten. Sie besteht aus Fuß, Eingang und Kurven dazwischen: keine bei der kleinen, 5 bei der mittleren, 12 bei der großen.'
    ]
  },
  curves(
    'Catch',
    'Catches a marble that drops in from above, from any side, and lets it out through its one opening. A marble rolling in through that opening runs up the slope and comes back out.',
    'Fängt eine Kugel, die von oben hineinfällt, egal von welcher Seite, und lässt sie durch die eine Öffnung hinaus. Rollt eine Kugel durch diese Öffnung hinein, läuft sie die Schräge hoch und kommt wieder zurück.'
  ),
  curves(
    'Drop',
    'The marble rolls in and falls straight down. Put a Catch or another piece that takes falling marbles below it in the same cell.',
    'Die Kugel rollt hinein und fällt nach unten. Stell im selben Feld einen Catch darunter oder etwas anderes, das fallende Kugeln aufnimmt.'
  ),
  curves('CurveTunnel', 'A curve with a roof.', 'Eine Kurve mit Dach.'),
  curves('StraightTunnel', 'A straight track with a roof.', 'Eine gerade Bahn mit Dach.'),
  curves(
    'SwitchTunnel',
    'A switch under a roof: marbles go left and right in turn.',
    'Eine Weiche mit Dach: Die Kugeln rollen abwechselnd nach links und rechts.'
  ),
  one(
    'BasicOpen',
    'track',
    'BasicOpen',
    'The frame for inserts. Catch, Drop, Splash and the curve and switch tunnels each need one.',
    'Der Rahmen für Einsätze. Catch, Drop, Splash sowie Kurven- und Weichentunnel brauchen je einen.'
  ),
  one(
    'BasicClosed',
    'track',
    'BasicClosed',
    'The closed frame that the goal basin sits in.',
    'Der geschlossene Rahmen, in dem das Zielbecken sitzt.'
  ),
  one(
    'BasicStraight',
    'track',
    'BasicStraight',
    'The frame for the straight tunnel.',
    'Der Rahmen für den geraden Tunnel.'
  ),
  curves(
    'K2In1Slope',
    'Joins two tracks into one and goes down by one small stacker.',
    'Führt zwei Bahnen zu einer zusammen und geht dabei einen kleinen Höhenstein nach unten.'
  ),
  curves(
    'K3In1Slope',
    'Joins three tracks into one and goes down by one small stacker.',
    'Führt drei Bahnen zu einer zusammen und geht dabei einen kleinen Höhenstein nach unten.'
  ),
  curves(
    'K120DoubleCurveSlope',
    'Two wide curves, each going down by one small stacker.',
    'Zwei weite Kurven, die jeweils einen kleinen Höhenstein nach unten führen.'
  ),
  curves(
    'KBoomerangSlope',
    'Three tight curves on one tile. The two outer ones go down by one small stacker.',
    'Drei enge Kurven auf einem Stein. Die beiden äußeren gehen einen kleinen Höhenstein nach unten.'
  ),
  curves(
    'KCrossingSlope',
    'Two straight lanes that cross and go down by one small stacker.',
    'Zwei gerade Bahnen, die sich kreuzen und einen kleinen Höhenstein nach unten gehen.'
  ),
  curves(
    'KCurveSlope1',
    'A tight and a wide curve, both going down by one small stacker.',
    'Eine enge und eine weite Kurve, beide einen kleinen Höhenstein nach unten.'
  ),
  curves(
    'KCurveSlope2',
    'The other way round: a tight and a wide curve, both going down by one small stacker.',
    'Andersherum: eine enge und eine weite Kurve, beide einen kleinen Höhenstein nach unten.'
  ),
  curves(
    'KJumpCrossingSlope',
    'Two lanes that cross, going down by one small stacker. Our simulation only follows one of them.',
    'Zwei Bahnen, die sich kreuzen und einen kleinen Höhenstein nach unten gehen. Unsere Simulation kennt nur eine davon.'
  ),

  // Action
  one(
    'Cannon',
    'action',
    'Cannon',
    'A magnet holds the marbles you load on one side. When a marble hits the other side it stays there, and the outermost loaded marble shoots off, fast enough to roll uphill. It fires once, then you have to load it again.',
    'Ein Magnet hält die Kugeln, die du auf einer Seite einlegst. Trifft eine Kugel auf die andere Seite, bleibt sie dort hängen, und die äußerste geladene Kugel schießt los, schnell genug für ein Stück bergauf. Das geht einmal, dann musst du neu laden.'
  ),
  one(
    'Cascade',
    'action',
    'Cascade',
    'A lift without batteries. The marble rolls in at the bottom, the arm tips over and lets it out on the opposite side about 9 small stackers higher. After three to four seconds it is ready for the next one. The two marbles inside are only weights and stay there.',
    'Ein Lift ohne Batterien. Die Kugel rollt unten hinein, der Arm kippt und lässt sie gegenüber etwa 9 kleine Höhensteine weiter oben hinaus. Nach drei bis vier Sekunden ist er wieder bereit. Die zwei Kugeln darin sind nur Gewichte und bleiben drin.'
  ),
  one(
    'Volcano',
    'action',
    'Volcano',
    'You load it with three marbles. When a marble rolls in it stays, and the three drop out on three sides. It works once, then you have to load it again.',
    'Du legst drei Kugeln ein. Rollt eine Kugel hinein, bleibt sie liegen, und die drei kommen an drei Seiten heraus. Das geht einmal, dann musst du neu laden.'
  ),
  one(
    'Splash',
    'action',
    'Splash',
    'You load it with three marbles. A marble that drops in from above stays, and the three roll out on three sides. It works once, then you have to load it again.',
    'Du legst drei Kugeln ein. Fällt eine Kugel von oben hinein, bleibt sie liegen, und die drei rollen an drei Seiten heraus. Das geht einmal, dann musst du neu laden.'
  ),
  one(
    'Catapult',
    'action',
    'Catapult',
    'Throws the marble over the opposite side in a high arc. In most saved courses it lands three cells further on. It works once, then you have to cock it again.',
    'Wirft die Kugel in hohem Bogen über die gegenüberliegende Seite. In den meisten gespeicherten Bahnen landet sie drei Felder weiter. Das geht einmal, dann musst du es neu spannen.'
  ),
  one(
    'Jumper',
    'action',
    'Jumper',
    'A spring throws the first marble up to a piece next to it, up to about 7 small stackers higher. Marbles after that just roll through.',
    'Eine Feder wirft die erste Kugel auf den Stein daneben, der bis zu etwa 7 kleine Höhensteine höher stehen kann. Danach rollen die Kugeln einfach durch.'
  ),
  one(
    'Flip',
    'action',
    'Flip',
    'The marble rolls in, the piece flips over and lets it out on the same side, about 7 small stackers higher. It works once, then you have to set it again.',
    'Die Kugel rollt hinein, das Teil klappt um und lässt sie auf derselben Seite wieder hinaus, etwa 7 kleine Höhensteine höher. Das geht einmal, dann musst du es zurückstellen.'
  ),
  one(
    'Transfer',
    'action',
    'Transfer',
    'An arm with a bowl. The marble rolls into the bowl at the top, the arm swings over and lets it out on the opposite side, a little lower. It works once, then you have to swing it back.',
    'Ein Arm mit einer Schale. Die Kugel rollt oben in die Schale, der Arm schwenkt hinüber und lässt sie gegenüber etwas tiefer hinaus. Das geht einmal, dann musst du ihn zurückschwenken.'
  ),
  one(
    'Bridge',
    'action',
    'Bridge',
    'The bridge is rolled up at first. The first marble unrolls it to the piece three cells further on. From then on it is a straight track.',
    'Am Anfang ist die Brücke eingerollt. Die erste Kugel rollt sie bis zum Stein drei Felder weiter aus. Danach ist sie eine gerade Bahn.'
  ),
  {
    parts: ['Zipline'],
    group: 'action',
    variants: [{ kind: 'ZiplineStart' }],
    text: [
      'A marble knocks a heavy ball off the start. The ball runs down the rope and knocks loose a marble that waits at the end piece. The end stands four cells away, lower than the start, and faces away from it. Keep the space under the rope free. It works once.',
      'Eine Kugel stößt am Start eine schwere Kugel an. Die saust am Seil hinunter und stößt am Ende eine wartende Kugel los. Das Endstück steht vier Felder entfernt, tiefer als der Start, und zeigt von ihm weg. Lass den Platz unter dem Seil frei. Das geht einmal.'
    ]
  },
  {
    parts: ['Trampoline'],
    group: 'action',
    variants: [
      { kind: 'Trampolin0', name: ['Flat', 'Flach'] },
      { kind: 'Trampolin1', name: ['One angled stacker', 'Ein schräger Höhenstein'] },
      { kind: 'Trampolin2', name: ['Two angled stackers', 'Zwei schräge Höhensteine'] }
    ],
    text: [
      'A marble that drops onto the mat bounces on in an arc. Flat, it keeps its direction. On angled stackers it always bounces towards the low side.',
      'Eine Kugel, die auf das Tuch fällt, springt im Bogen weiter. Flach behält sie ihre Richtung. Auf schrägen Höhensteinen springt sie immer zur tieferen Seite.'
    ]
  },
  {
    parts: ['Mixer'],
    group: 'action',
    variants: [
      {
        kind: 'MixerSameExits',
        name: ['Openings above each other', 'Öffnungen übereinander']
      },
      { kind: 'MixerOffsetExits', name: ['Openings offset', 'Öffnungen versetzt'] }
    ],
    text: [
      'Three ways in at the top, three ways out at the bottom. Inside, the marble lands on a part that turns, so each marble leaves one opening further round than the one before. You can put the top on in two ways.',
      'Oben drei Eingänge, unten drei Ausgänge. Innen fällt die Kugel auf ein Teil, das sich dreht. Jede Kugel kommt deshalb eine Öffnung weiter heraus als die vorige. Das Oberteil kannst du auf zwei Arten aufsetzen.'
    ]
  },
  one(
    'Splitter',
    'action',
    'Splitter',
    'Slow marbles coming in at the top drop through and leave on two opposite sides in turn. A fast one rolls straight across the top.',
    'Langsame Kugeln, die oben hineinrollen, fallen durch und kommen abwechselnd an zwei gegenüberliegenden Seiten heraus. Eine schnelle rollt oben geradeaus drüber.'
  ),
  one(
    'Turntable',
    'action',
    'Turntable',
    'The top has one straight lane, every other way in is a hole. A marble that falls into a hole leaves at the bottom, one side further round, and turns the top by one step, so the straight lane moves with it.',
    'Oben gibt es eine gerade Bahn, jeder andere Eingang ist ein Loch. Fällt eine Kugel hinein, kommt sie unten eine Seite weiter heraus und dreht das Oberteil um eine Stufe. Die gerade Bahn wandert mit.'
  ),
  one(
    'Helix',
    'action',
    'Helix',
    'Marbles roll in at the top from any side and leave at the bottom on the opposite side.',
    'Kugeln rollen oben von einer beliebigen Seite hinein und kommen unten auf der gegenüberliegenden Seite heraus.'
  ),
  {
    parts: ['Carousel'],
    group: 'action',
    variants: [
      {
        kind: 'CarouselSameExits',
        name: ['Openings above each other', 'Öffnungen übereinander']
      },
      { kind: 'CarouselOffsetExits', name: ['Openings offset', 'Öffnungen versetzt'] }
    ],
    text: [
      'A marble that rolls in at one of the higher openings parks there. The next marble turns the carousel: the parked one rolls out at the opening next to its entrance, on its own level, and the new one parks. Both levels turn together, so a marble at the top also pushes on one at the bottom. It takes a marble with enough speed to turn it.',
      'Eine Kugel, die an einer der höheren Öffnungen hineinrollt, parkt dort. Die nächste Kugel dreht das Karussell: Die geparkte rollt auf ihrer Ebene an der Öffnung neben ihrem Eingang heraus und die neue parkt. Beide Ebenen drehen sich zusammen, eine Kugel oben schiebt also auch eine unten weiter. Die Kugel braucht genug Schwung, um es zu drehen.'
    ]
  },
  {
    parts: ['Dipper'],
    group: 'action',
    variants: LEFT_RIGHT('DipperLeft', 'DipperRight'),
    text: [
      'Takes a marble in at the top and scoops it down to the side. It wants a medium speed: a marble that is too slow falls down between the tiles, one that is too fast flies past. Don’t put a tight curve right before it.',
      'Nimmt die Kugel oben auf und schaufelt sie zur Seite nach unten. Sie braucht ein mittleres Tempo: Zu langsam fällt sie zwischen den Bausteinen herunter, zu schnell fliegt sie vorbei. Bau direkt davor keine enge Kurve ein.'
    ]
  },
  one(
    'Hammer',
    'action',
    'Hammer',
    'Hits the marble as it rolls through and sends it on with more speed.',
    'Gibt der Kugel beim Durchrollen einen Schlag und schickt sie schneller weiter.'
  ),
  one(
    'Loop',
    'action',
    'Loop',
    'The marble goes once round the loop and leaves on the opposite side. Give it enough of a slope beforehand.',
    'Die Kugel fährt einmal durch den Looping und kommt gegenüber heraus. Bau davor genug Gefälle ein.'
  ),
  one(
    'TipTube',
    'action',
    'TipTube',
    'Collects marbles that roll in at its higher opening. Once three are in, it tips and lets them out together at the lower opening on the side next to it. The openings are about two small stackers apart in height.',
    'Sammelt Kugeln, die an der höheren Öffnung hineinrollen. Sind drei drin, kippt es und lässt sie zusammen an der tieferen Öffnung auf der Seite daneben heraus. Die Öffnungen liegen etwa zwei kleine Höhensteine auseinander.'
  ),
  {
    parts: ['ColorSwap'],
    group: 'action',
    variants: [
      { kind: 'ColorSwapPreloaded', name: ['Loaded', 'Geladen'] },
      { kind: 'ColorSwapEmpty', name: ['Empty', 'Leer'] }
    ],
    text: [
      'A marble rolls in and one leaves on the opposite side. Load a marble of another colour, and it looks as if the marble changed colour.',
      'Eine Kugel rollt hinein, gegenüber kommt eine heraus. Mit einer andersfarbigen Kugel darin sieht es aus, als hätte die Kugel die Farbe gewechselt.'
    ]
  },
  {
    parts: ['LiftEntrance', 'LiftHeightTube', 'LiftExit'],
    group: 'action',
    title: ['Lift', 'Lift'],
    variants: [
      { kind: 'LiftSmall', name: ['One tube', 'Ein Rohr'] },
      { kind: 'LiftLarge', name: ['Two tubes', 'Zwei Rohre'] }
    ],
    text: [
      'Carries marbles up and lets them out at the top on the opposite side, 14 small stackers higher with one tube and 21 with two.',
      'Bringt Kugeln nach oben und lässt sie dort gegenüber hinaus, mit einem Rohr 14 kleine Höhensteine höher, mit zwei Rohren 21.'
    ]
  },
  {
    parts: ['VerticalCannon'],
    group: 'action',
    variants: [
      { kind: 'VerticalCannon0', name: ['Straight on', 'Geradeaus'] },
      { kind: 'VerticalCannon60', name: ['Turned by 60°', 'Um 60° gedreht'] },
      { kind: 'VerticalCannon120', name: ['Turned by 120°', 'Um 120° gedreht'] },
      { kind: 'VerticalCannon180', name: ['Turned by 180°', 'Um 180° gedreht'] },
      { kind: 'VerticalCannon240', name: ['Turned by 240°', 'Um 240° gedreht'] },
      { kind: 'VerticalCannon300', name: ['Turned by 300°', 'Um 300° gedreht'] }
    ],
    text: [
      'Sends a marble straight up and out at the top, 21 small stackers higher. You can turn the top to choose the side it leaves on.',
      'Schickt eine Kugel senkrecht nach oben. Sie kommt 21 kleine Höhensteine höher heraus. Das Oberteil kannst du drehen und so die Seite wählen.'
    ]
  },
  {
    parts: ['SpaceTube'],
    group: 'action',
    variants: [
      { kind: 'SpaceTubeAligned', name: ['In line', 'Gerade'] },
      { kind: 'SpaceTubeUnaligned', name: ['Offset', 'Versetzt'] }
    ],
    unknown: true
  },

  // POWER
  one(
    'Elevator',
    'power',
    'Elevator',
    'A battery lift. The marble rolls in at the bottom and leaves on a side next to it, 14 small stackers higher.',
    'Ein Batterie-Lift. Die Kugel rollt unten hinein und kommt an der Seite daneben 14 kleine Höhensteine höher heraus.'
  ),
  one(
    'Lever',
    'power',
    'Lever',
    'A battery-driven arm lifts the marble to the opposite side, about 9 small stackers higher, and swings back by itself. With no piece at the top, the marble rolls on at the bottom.',
    'Ein Arm mit Batterie hebt die Kugel auf die gegenüberliegende Seite, etwa 9 kleine Höhensteine höher, und schwenkt von selbst zurück. Steht oben kein Stein, rollt die Kugel unten weiter.'
  ),
  {
    parts: ['DropdownSwitch'],
    group: 'power',
    variants: LEFT_RIGHT('DropdownSwitchLeft', 'DropdownSwitchRight'),
    text: [
      'A POWER switch. Its single opening is 4 small stackers higher than the other two.',
      'Eine POWER-Weiche. Die einzelne Öffnung liegt 4 kleine Höhensteine höher als die beiden anderen.'
    ]
  },
  one(
    'Queue',
    'power',
    'Queue',
    'Marbles come in on three sides, one small stacker higher, and leave through the one opening opposite.',
    'Kugeln kommen an drei Seiten einen kleinen Höhenstein höher herein und verlassen den Stein durch die eine Öffnung gegenüber.'
  ),
  one(
    'Trigger',
    'power',
    'Trigger',
    'The marble rolls straight through and sends a signal to other POWER pieces.',
    'Die Kugel rollt geradeaus durch und löst ein Signal für andere POWER-Elemente aus.'
  ),
  one(
    'FinishTrigger',
    'power',
    'FinishTrigger',
    'Sends a POWER signal when a marble rolls over it. The marble can roll on or finish here.',
    'Löst ein POWER-Signal aus, wenn eine Kugel darüberrollt. Die Kugel kann weiterrollen oder hier ankommen.'
  ),
  one(
    'FinishArena',
    'power',
    'FinishArena',
    'A finish with one way in.',
    'Ein Ziel mit einem Eingang.'
  ),
  one(
    'ElectricCannon',
    'power',
    'ElectricCannon',
    'Sends marbles on with more speed, using battery power.',
    'Schickt Kugeln mit Batteriestrom schneller weiter.'
  ),
  {
    parts: ['Releaser'],
    group: 'action',
    variants: [
      { kind: 'Releaser1', name: ['Setting 1', 'Stellung 1'] },
      { kind: 'Releaser2', name: ['Setting 2', 'Stellung 2'] },
      { kind: 'Releaser3', name: ['Setting 3', 'Stellung 3'] },
      { kind: 'Releaser4', name: ['Setting 4', 'Stellung 4'] }
    ]
  },
  one('Controller', 'power', 'Controller'),
  one('Connect', 'power', 'Connect'),
  one('Sound', 'power', 'Sound'),
  one('Dynamo', 'power', 'Dynamo'),
  one('TurboLift', 'action', 'TurboLift'),

  // SkyTrax
  one(
    'KstStarter',
    'skytrax',
    'KstStarter',
    'The SkyTrax start. It lets up to three marbles go at once, one on each open side.',
    'Der SkyTrax-Start. Er lässt bis zu drei Kugeln gleichzeitig los, an jeder offenen Seite eine.'
  ),
  one(
    'KstFinish',
    'skytrax',
    'KstFinish',
    'The SkyTrax finish. Marbles can come in from all six sides.',
    'Das SkyTrax-Ziel. Kugeln können von allen sechs Seiten hinein.'
  ),
  one(
    'Kst3In1',
    'skytrax',
    'Kst3In1',
    'Three ways in, one way out.',
    'Drei Eingänge, ein Ausgang.'
  ),
  one(
    'Kst2In1L',
    'skytrax',
    'Kst2In1L',
    'Joins two tracks into one, with a separate tight curve on the left.',
    'Führt zwei Bahnen zu einer zusammen, links liegt noch eine enge Kurve für sich.'
  ),
  one(
    'Kst2In1R',
    'skytrax',
    'Kst2In1R',
    'Joins two tracks into one, with a separate tight curve on the right.',
    'Führt zwei Bahnen zu einer zusammen, rechts liegt noch eine enge Kurve für sich.'
  ),
  one(
    'KstCrossingCatchDrop',
    'skytrax',
    'KstCrossingCatchDrop',
    'Two straight lanes that cross. Beside them are a hole down to the piece below and a landing spot for marbles from above.',
    'Zwei gerade Bahnen, die sich kreuzen. Daneben liegen ein Loch zum Stein darunter und eine Mulde für Kugeln von oben.'
  ),
  one(
    'KstCurveCatch',
    'skytrax',
    'KstCurveCatch',
    'A tight and a wide curve, plus an opening that catches marbles from above.',
    'Eine enge und eine weite Kurve. Dazu eine Öffnung, die Kugeln von oben auffängt.'
  ),
  one(
    'KstCurveDrop',
    'skytrax',
    'KstCurveDrop',
    'A tight and a wide curve, plus a way down to a piece below.',
    'Eine enge und eine weite Kurve. Dazu ein Weg nach unten zu einem Stein darunter.'
  ),
  one(
    'KstGtDrop',
    'skytrax',
    'KstGtDrop',
    'A funnel with three ways in. The marble drops through to the piece below.',
    'Ein Trichter mit drei Eingängen. Die Kugel fällt hindurch auf den Stein darunter.'
  ),
  one(
    'KstMultiCatchDrop',
    'skytrax',
    'KstMultiCatchDrop',
    'Three ways in lead to holes, where marbles drop to the piece below. Three landing spots between them catch marbles from above and let them out.',
    'Drei Eingänge führen zu Löchern, durch die Kugeln auf den Stein darunter fallen. Drei Mulden dazwischen fangen Kugeln von oben auf und lassen sie hinaus.'
  ),
  one(
    'KstMultiCatcher',
    'skytrax',
    'KstMultiCatcher',
    'Catches marbles from above and lets them out on one side.',
    'Fängt Kugeln von oben und lässt sie an einer Seite hinaus.'
  ),
  one(
    'Kst180Catch6060',
    'skytrax',
    'Kst180Catch6060',
    'Two tight curves, plus an opening that catches marbles from above.',
    'Zwei enge Kurven. Dazu eine Öffnung, die Kugeln von oben auffängt.'
  ),
  one(
    'Kst120CatchDrop60L',
    'skytrax',
    'Kst120CatchDrop60L',
    'Has a tight curve on the left, a hole down to the piece below and a landing spot that catches marbles from above.',
    'Hat links eine enge Kurve, ein Loch zum Stein darunter und eine Mulde, die Kugeln von oben auffängt.'
  ),
  one(
    'Kst120CatchDrop60R',
    'skytrax',
    'Kst120CatchDrop60R',
    'Has a tight curve on the right, a hole down to the piece below and a landing spot that catches marbles from above.',
    'Hat rechts eine enge Kurve, ein Loch zum Stein darunter und eine Mulde, die Kugeln von oben auffängt.'
  ),
  ...(
    [
      ['L', 'left', 'links'],
      ['R', 'right', 'rechts']
    ] as const
  ).flatMap(([d, en, de]) =>
    (
      [
        [
          'KstSpiral120CatchDropCatch',
          `A short curve to the ${en} that ends in a hole. The marble drops through to the piece below. Next to it are a second hole with its own way in and two landing spots that catch marbles from above.`,
          `Eine kurze Kurve nach ${de}, die in einem Loch endet. Die Kugel fällt hindurch auf den Stein darunter. Daneben liegen ein zweites Loch mit eigenem Eingang und zwei Mulden, die Kugeln von oben auffangen.`
        ],
        [
          'KstSpiral180CatchDrop',
          `Takes the marble half way round to the ${en} and drops it through a hole to the piece below. Next to it are a second hole with its own way in and a landing spot that catches marbles from above.`,
          `Führt die Kugel ${de} herum bis zur anderen Seite und lässt sie durch ein Loch auf den Stein darunter fallen. Daneben liegen ein zweites Loch mit eigenem Eingang und eine Mulde, die Kugeln von oben auffängt.`
        ],
        [
          'KstSpiral240Catch',
          `Takes the marble a long way round to the ${en} and drops it through a hole to the piece below. A landing spot next to it catches marbles from above.`,
          `Führt die Kugel in weitem Bogen ${de} herum und lässt sie durch ein Loch auf den Stein darunter fallen. Eine Mulde daneben fängt Kugeln von oben auf.`
        ],
        [
          'KstSpiral300',
          `Takes the marble almost all the way round to the ${en} and drops it through a hole to the piece below.`,
          `Führt die Kugel ${de} herum fast einmal im Kreis und lässt sie durch ein Loch auf den Stein darunter fallen.`
        ]
      ] as const
    ).map(([k, english, german]) => one(k + d, 'skytrax', k + d, english, german))
  ),
  one('Connector', 'skytrax', 'Connector'),
  ...(
    [
      ['KstBernoulliL', 'left', 'links', 30],
      ['KstBernoulliR', 'right', 'rechts', 30],
      ['KstSlide60L', 'left', 'links', 60],
      ['KstSlide60R', 'right', 'rechts', 60],
      ['KstSlide120L', 'left', 'links', 120],
      ['KstSlide120R', 'right', 'rechts', 120]
    ] as const
  ).map(([part, en, de, degrees]) =>
    one(
      part,
      'skytrax',
      part,
      `A SkyTrax slide that turns ${degrees}° to the ${en} on its way down.`,
      `Eine SkyTrax-Rutsche, die auf dem Weg nach unten ${degrees}° nach ${de} dreht.`
    )
  ),
  one('KstHs5', 'skytrax', 'KstHs5', 'Raises SkyTrax pieces.', 'Hebt SkyTrax-Teile an.'),
  one('KstHs20', 'skytrax', 'KstHs20', 'Raises SkyTrax pieces.', 'Hebt SkyTrax-Teile an.'),

  // Rails
  one(
    'StraightSmall',
    'rails',
    'StraightSmall',
    'Joins two tiles with one free cell between them. In saved courses it drops by up to 5 small stackers.',
    'Verbindet zwei Steine, zwischen denen ein Feld frei ist. In gespeicherten Bahnen überwindet sie bis zu 5 kleine Höhensteine.'
  ),
  one(
    'StraightMedium',
    'rails',
    'StraightMedium',
    'Joins two tiles with two free cells between them. In saved courses it drops by up to 7 small stackers.',
    'Verbindet zwei Steine, zwischen denen zwei Felder frei sind. In gespeicherten Bahnen überwindet sie bis zu 7 kleine Höhensteine.'
  ),
  one(
    'StraightLarge',
    'rails',
    'StraightLarge',
    'Joins two tiles with three free cells between them. In saved courses it drops by up to 8 small stackers.',
    'Verbindet zwei Steine, zwischen denen drei Felder frei sind. In gespeicherten Bahnen überwindet sie bis zu 8 kleine Höhensteine.'
  ),
  one(
    'Bernoulli',
    'rails',
    'Bernoulli',
    'A long, steep slide over four cells. In saved courses its top stands 13 to 15 small stackers above the bottom.',
    'Eine lange, steile Rutsche über vier Felder. In gespeicherten Bahnen liegt ihr oberes Ende 13 bis 15 kleine Höhensteine über dem unteren.'
  ),
  one(
    'BernoulliSmallStraight',
    'rails',
    'BernoulliSmallStraight',
    'A short, steep slide. In saved courses its top stands 5 to 7 small stackers above the bottom.',
    'Eine kurze, steile Rutsche. In gespeicherten Bahnen liegt ihr oberes Ende 5 bis 7 kleine Höhensteine über dem unteren.'
  ),
  one(
    'BernoulliSmallLeft',
    'rails',
    'BernoulliSmallLeft',
    'A short, steep slide with a left-hand bend. In saved courses its top stands 5 to 7 small stackers above the bottom.',
    'Eine kurze, steile Rutsche mit Linkskurve. In gespeicherten Bahnen liegt ihr oberes Ende 5 bis 7 kleine Höhensteine über dem unteren.'
  ),
  one(
    'BernoulliSmallRight',
    'rails',
    'BernoulliSmallRight',
    'A short, steep slide with a right-hand bend. In saved courses its top stands 5 to 7 small stackers above the bottom.',
    'Eine kurze, steile Rutsche mit Rechtskurve. In gespeicherten Bahnen liegt ihr oberes Ende 5 bis 7 kleine Höhensteine über dem unteren.'
  ),
  one(
    'DropHill',
    'rails',
    'DropHill',
    'A rail with a hill in it. It joins two tiles with three free cells between them.',
    'Eine Schiene mit einem Hügel. Sie verbindet zwei Steine, zwischen denen drei Felder frei sind.'
  ),
  one(
    'DropValley',
    'rails',
    'DropValley',
    'A rail with a dip in it. It joins two tiles with three free cells between them.',
    'Eine Schiene mit einer Senke. Sie verbindet zwei Steine, zwischen denen drei Felder frei sind.'
  ),
  one(
    'FlexTube',
    'rails',
    'FlexTube',
    'A bendy tube that takes the marble down in almost any direction. In saved courses its ends are 7 small stackers apart in height.',
    'Ein biegsamer Schlauch, der die Kugel in fast jede Richtung nach unten bringt. In gespeicherten Bahnen liegen seine Enden 7 kleine Höhensteine auseinander.'
  ),
  one(
    'Narrow',
    'rails',
    'Narrow',
    'A narrow rail. It joins two tiles with four free cells between them.',
    'Eine schmale Schiene. Sie verbindet zwei Steine, zwischen denen vier Felder frei sind.'
  ),
  one(
    'Slow',
    'rails',
    'Slow',
    'A rail that slows the marble down. It joins two tiles with four free cells between them.',
    'Eine Schiene, die die Kugel bremst. Sie verbindet zwei Steine, zwischen denen vier Felder frei sind.'
  ),
  one(
    'UTurn',
    'rails',
    'UTurn',
    'Turns the marble round and brings it back into the same cell, usually 7 small stackers lower.',
    'Lässt die Kugel umdrehen und bringt sie zurück ins selbe Feld, meist 7 kleine Höhensteine tiefer.'
  ),
  one('Catcher', 'rails', null),

  // Height
  one(
    'Stacker',
    'height',
    'Stacker',
    'Raises whatever stands on it. One large stacker is as high as two small ones.',
    'Hebt an, was darauf steht. Ein großer Höhenstein ist so hoch wie zwei kleine.'
  ),
  one(
    'StackerSmall',
    'height',
    'StackerSmall',
    'Half as high as a large stacker.',
    'Halb so hoch wie ein großer Höhenstein.'
  ),
  one(
    'StackerAngled',
    'height',
    'StackerAngled',
    'A slanted stacker that tilts a trampoline.',
    'Ein schräger Höhenstein, der ein Trampolin neigt.'
  ),
  one(
    'StackerTowerClosed',
    'height',
    'StackerTowerClosed',
    'As high as 7 large stackers. Walls hang between two towers.',
    'So hoch wie 7 große Höhensteine. Zwischen zwei Türmen lassen sich Wände einhängen.'
  ),
  one(
    'StackerTowerOpened',
    'height',
    'StackerTowerOpened',
    'As high as 7 large stackers and hollow, so marbles can fall through it.',
    'So hoch wie 7 große Höhensteine und innen hohl. Kugeln können hindurchfallen.'
  ),
  one(
    'WallSmall',
    'height',
    'WallSmall',
    'Hangs between two stacker towers and holds balconies.',
    'Hängt zwischen zwei Türmen und trägt Balkone.'
  ),
  one(
    'WallMedium',
    'height',
    'WallMedium',
    'Hangs between two stacker towers and holds balconies.',
    'Hängt zwischen zwei Türmen und trägt Balkone.'
  ),
  one(
    'WallLarge',
    'height',
    'WallLarge',
    'Hangs between two stacker towers and holds balconies.',
    'Hängt zwischen zwei Türmen und trägt Balkone.'
  ),
  one(
    'Balcony',
    'height',
    'Balcony',
    'Clips onto a wall and gives you one more cell to build on.',
    'Wird an eine Wand geklemmt und gibt dir ein weiteres Feld zum Bauen.'
  ),
  one(
    'DoubleBalcony',
    'height',
    'DoubleBalcony',
    'Sits on a stacker or a tower and gives you an extra cell to build on. It is one small stacker thick.',
    'Sitzt auf einem Höhenstein oder Turm und gibt dir ein zusätzliches Feld zum Bauen. Er ist so dick wie ein kleiner Höhenstein.'
  ),
  one(
    'LightBase',
    'height',
    'LightBase',
    'Lights up the clear stackers above it. It is as high as 4 small stackers.',
    'Beleuchtet die durchsichtigen Höhensteine darüber. Sie ist so hoch wie 4 kleine Höhensteine.'
  ),
  one(
    'LightStacker',
    'height',
    'LightStacker',
    'A clear large stacker for the light base. It also works as a normal one.',
    'Ein durchsichtiger großer Höhenstein für die Light Base. Er geht auch als normaler Höhenstein.'
  ),
  one(
    'LightStackerSmall',
    'height',
    'LightStackerSmall',
    'A clear small stacker for the light base. It also works as a normal one.',
    'Ein durchsichtiger kleiner Höhenstein für die Light Base. Er geht auch als normaler Höhenstein.'
  ),

  // Plates
  one(
    'BaseLayer',
    'plates',
    'BaseLayer',
    'The plate everything stands on. It has 27 full cells and joins up with others.',
    'Die Platte, auf der alles steht. Sie hat 27 ganze Felder und lässt sich mit anderen verbinden.'
  ),
  one('MiniBaseLayer', 'plates', null),
  one('HalfMiniBaseLayer', 'plates', null),
  one('MicroBaseLayer', 'plates', null),
  one(
    'LargeClearLayer',
    'plates',
    'LargeClearLayer',
    'A second floor with 19 cells. It rests on columns of stackers, and you can build on it and under it.',
    'Ein zweites Stockwerk mit 19 Feldern. Es ruht auf Säulen aus Höhensteinen. Du kannst darauf und darunter bauen.'
  ),
  one(
    'SmallClearLayer',
    'plates',
    'SmallClearLayer',
    'A second floor with 7 cells. It rests on columns of stackers, and you can build on it and under it.',
    'Ein zweites Stockwerk mit 7 Feldern. Es ruht auf Säulen aus Höhensteinen. Du kannst darauf und darunter bauen.'
  )
];
