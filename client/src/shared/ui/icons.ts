import Anvil from "@lucide/svelte/icons/anvil";
import ArrowUp from "@lucide/svelte/icons/arrow-up";
import Ban from "@lucide/svelte/icons/ban";
import Eye from "@lucide/svelte/icons/eye";
import Flag from "@lucide/svelte/icons/flag";
import Bell from "@lucide/svelte/icons/bell";
import Building from "@lucide/svelte/icons/building";
import Check from "@lucide/svelte/icons/check";
import ChevronDown from "@lucide/svelte/icons/chevron-down";
import ChevronRight from "@lucide/svelte/icons/chevron-right";
import ChevronsUp from "@lucide/svelte/icons/chevrons-up";
import Coins from "@lucide/svelte/icons/coins";
import Droplet from "@lucide/svelte/icons/droplet";
import FlaskConical from "@lucide/svelte/icons/flask-conical";
import Footprints from "@lucide/svelte/icons/footprints";
import Fuel from "@lucide/svelte/icons/fuel";
import Heart from "@lucide/svelte/icons/heart";
import Hexagon from "@lucide/svelte/icons/hexagon";
import Hourglass from "@lucide/svelte/icons/hourglass";
import Info from "@lucide/svelte/icons/info";
import Landmark from "@lucide/svelte/icons/landmark";
import LocateFixed from "@lucide/svelte/icons/locate-fixed";
import Lock from "@lucide/svelte/icons/lock";
import MapIcon from "@lucide/svelte/icons/map";
import Medal from "@lucide/svelte/icons/medal";
import Minus from "@lucide/svelte/icons/minus";
import Mountain from "@lucide/svelte/icons/mountain";
import Pickaxe from "@lucide/svelte/icons/pickaxe";
import Plus from "@lucide/svelte/icons/plus";
import Power from "@lucide/svelte/icons/power";
import Radiation from "@lucide/svelte/icons/radiation";
import Road from "@lucide/svelte/icons/road";
import Route from "@lucide/svelte/icons/route";
import Scale from "@lucide/svelte/icons/scale";
import Settings from "@lucide/svelte/icons/settings";
import Search from "@lucide/svelte/icons/search";
import Shield from "@lucide/svelte/icons/shield";
import Skull from "@lucide/svelte/icons/skull";
import Swords from "@lucide/svelte/icons/swords";
import Target from "@lucide/svelte/icons/target";
import Trash2 from "@lucide/svelte/icons/trash-2";
import Tent from "@lucide/svelte/icons/tent";
import TowerControl from "@lucide/svelte/icons/tower-control";
import TriangleAlert from "@lucide/svelte/icons/triangle-alert";
import Users from "@lucide/svelte/icons/users";
import Wheat from "@lucide/svelte/icons/wheat";
import X from "@lucide/svelte/icons/x";
import Zap from "@lucide/svelte/icons/zap";
import ZapOff from "@lucide/svelte/icons/zap-off";

import ArmoredCarrier from "./ArmoredCarrier.svelte";
import Rifle from "./Rifle.svelte";

/**
 * The game's icons, by meaning rather than by drawing: art can be swapped without touching their usages.
 *
 * Equipment uses custom drawings alongside the Lucide set.
 */
export const icons = {
  // resources, mirroring `core::simulation::resources::Resource`
  credits: Coins,
  water: Droplet,
  food: Wheat,
  electricity: Zap,
  metals: Anvil,
  oil: Fuel,
  uranium: Radiation,
  small_arms: Rifle,
  vehicles: ArmoredCarrier,
  research: FlaskConical,
  // game
  population: Users,
  settlement: Building,
  mayor: Landmark,
  attack: Swords,
  defense: Shield,
  target: Target,
  movement: Footprints,
  health: Heart,
  turn: Hourglass,
  map: MapIcon,
  elevation: Mountain,
  visibility: Eye,
  supply: Route,
  road: Road,
  upgrade: ArrowUp,
  demolish: Trash2,
  switch: Power,
  district: Hexagon,
  outpost: TowerControl,
  division: ChevronsUp,
  experience: Medal,
  balance: Scale,
  unpowered: ZapOff,
  raid: Skull,
  lair: Tent,
  // the map's lenses
  deposits: Pickaxe,
  territory: Flag,
  // interface
  close: X,
  "chevron-down": ChevronDown,
  "chevron-right": ChevronRight,
  plus: Plus,
  minus: Minus,
  check: Check,
  info: Info,
  search: Search,
  warning: TriangleAlert,
  lock: Lock,
  unavailable: Ban,
  locate: LocateFixed,
  notifications: Bell,
  settings: Settings,
};

export type IconName = keyof typeof icons;
