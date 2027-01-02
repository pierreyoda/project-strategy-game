import type { EventOutcome, EventView } from "../../state/events";

/** Events of the default scenario, as the stories and the tests show them. */

const TAXES = { figure: "taxes", of: null, percent: -25, units: 0 } as const;

export const CROWDED: EventView = {
  number: 3,
  icon: "population",
  settlement: 0,
  unit: null,
  about: "Landfall",
  tile: 0,
  title: "No room left",
  text: "Families sleep in the stairwells of Landfall, and the queue for a flat goes round the block twice.",
  options: [
    {
      id: "shelters",
      text: "Put up shelters",
      cost: { credits: 160 },
      lacking: [],
      closed: null,
      does: [
        {
          type: "lasting",
          turns: 12,
          settlement: null,
          everywhere: false,
          effects: [{ figure: "housing", of: null, percent: 20, units: 0 }],
        },
      ],
    },
    {
      id: "offices",
      text: "Have them sleep in the offices",
      cost: {},
      lacking: [],
      closed: null,
      does: [
        {
          type: "lasting",
          turns: 8,
          settlement: null,
          everywhere: false,
          effects: [{ figure: "housing", of: null, percent: 10, units: 0 }, TAXES],
        },
      ],
    },
    {
      id: "wait",
      text: "They will manage",
      cost: {},
      lacking: [],
      closed: null,
      does: [
        {
          type: "chance",
          percent: 40,
          then: [{ type: "people", change: -600, settlement: null }],
          otherwise: [{ type: "nothing" }],
        },
      ],
    },
  ],
};

/** The same, short of credits. */
export const CROWDED_AND_POOR: EventView = {
  ...CROWDED,
  options: CROWDED.options.map((option) =>
    option.id === "shelters"
      ? { ...option, lacking: [{ resource: "credits", missing: 45, turns: 3, noRoom: false }] }
      : option,
  ),
};

/** About the whole nation, with an option nobody knows the end of, and one that is closed. */
export const SHAFT: EventView = {
  number: 4,
  icon: "deposits",
  settlement: null,
  unit: null,
  about: null,
  tile: null,
  title: "The bottom of the shaft",
  text: "A machine the size of a house, older than the hills above it. It taps out thirteen, and waits.",
  options: [
    {
      id: "reply",
      text: "Tap out seventeen",
      cost: {},
      lacking: [],
      closed: null,
      does: [{ type: "unknown" }, { type: "follow", turns: 6 }],
    },
    {
      id: "ask",
      text: "Ask the listening post",
      cost: { credits: 60, metals: 40 },
      lacking: [],
      closed: "Nobody listened to it",
      does: [{ type: "research", points: 40, lost: 20 }],
    },
    {
      id: "wire",
      text: "Wire it to the grid",
      cost: {},
      lacking: [],
      closed: null,
      does: [
        {
          type: "lasting",
          turns: 25,
          settlement: null,
          everywhere: true,
          effects: [{ figure: "electricity", of: null, percent: 0, units: -1 }],
        },
      ],
    },
    {
      id: "scrap",
      text: "Take it apart",
      cost: {},
      lacking: [],
      closed: null,
      does: [
        { type: "gain", resource: "metals", amount: 40, lost: 0 },
        { type: "gain", resource: "uranium", amount: 3, lost: 0 },
      ],
    },
  ],
};

export const LEFT: EventOutcome = {
  icon: CROWDED.icon,
  title: CROWDED.title,
  about: CROWDED.about,
  tile: CROWDED.tile,
  chosen: "They will manage",
  came: [{ type: "people", change: -600, settlement: null }],
};

/** Of raiders who would rather be paid. */
export const RANSOM: EventView = {
  number: 5,
  icon: "raid",
  settlement: null,
  unit: null,
  about: null,
  tile: null,
  title: "A price to go elsewhere",
  text: "Bandits gather for a raid on us. Their envoy says they could just as well go elsewhere, and names a sum.",
  options: [
    {
      id: "pay",
      text: "Pay them",
      cost: { credits: 110 },
      lacking: [],
      closed: null,
      does: [{ type: "truce", raiders: "Bandits", turns: 30, strength: 55 }],
    },
    {
      id: "refuse",
      text: "Send the envoy back",
      cost: {},
      lacking: [],
      closed: null,
      does: [{ type: "nothing" }],
    },
  ],
};
