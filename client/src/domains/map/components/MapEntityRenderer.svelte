<script lang="ts" module>
  import { Container, Graphics, GraphicsContext, Sprite, Texture } from "pixi.js";
  import { onMount } from "svelte";

  import { rankShield } from "../../rankShield";
  import type { PixiContext } from "../../../shared/pixi";
  import {
    CHEVRON_LAYOUT,
    COMPANY_LAYOUTS,
    type CompanyState,
    type EntityPlacement,
    type EntityStrength,
    type MapEntity,
    SPRITE_FRAME,
    USE_NATO_COUNTERS,
    companyRows,
    companyStates,
    entityCoords,
    inDrawOrder,
  } from "../entities";
  import { type EntityTextures, loadEntityTextures, spriteTextures } from "../entityTextures";
  import { type HexLayout, hexCenter, wrapBounds } from "../hexLayout";
  import { greyTexture, greyTint } from "../greyTextures";
  import type { HexMapData } from "../hexMap";
  import { DIMMED_ALPHA } from "../lensLook";

  /**
   * Heights of a hex on screen, in pixels, over which the sprites fade in over the tokens.
   *
   * The same window as the tiles' own textures in `HexMapRenderer`: the map changes from a diagram
   * into a place all at once, rather than growing buildings over flat colors.
   */
  const SPRITES_FADE_IN = { from: 16, to: 32 };
  /** Over the map, under the fog: what a nation cannot see, it cannot see the settlements of. See `GameView`. */
  const ENTITIES_Z_INDEX = 5;
  /** Corner radius of a token, as a share of its side. */
  const TOKEN_CORNER = 0.2;
  const COMPANY_LAYOUT = USE_NATO_COUNTERS ? COMPANY_LAYOUTS.counter : COMPANY_LAYOUTS.painted;
  /** The design system's tokens a company is drawn with - `--color-ground`, `--color-line-strong`, `--color-warning` - and its light. */
  const COMPANY_COLORS = { disc: 0x090e14, rim: 0x405670, warning: 0xf0b43c, light: 0xf6fbff, glow: 0xbfe9ff };

  /** The dark disc every company sits on, at a radius of 1, rimmed like the HUD's panels. */
  const disc = (shape: GraphicsContext) =>
    shape.circle(0, 0, 1).fill(COMPANY_COLORS.disc).stroke({ width: 0.065, color: COMPANY_COLORS.rim });
  /**
   * A company's circle at a radius of 1, to scale: every one sits on a dark disc of its own, so that
   * it reads on any ground. Active, a white core in a soft glow; suppressed, a ring in the warning
   * colour; lost, a faint socket, so that the unit's full size still shows.
   */
  const COMPANY_SHAPES: Record<CompanyState, () => GraphicsContext> = {
    active: () => {
      const shape = new GraphicsContext();
      if (!USE_NATO_COUNTERS) {
        return shape
          .circle(0, 0, 1)
          .fill(0x081625)
          .circle(0, 0, 24 / 38)
          .fill(0xfffbed);
      }
      // the glow, as rings fading out rather than a filter on every counter
      for (const [radius, alpha] of [
        [1.3, 0.08],
        [1.2, 0.14],
        [1.1, 0.22],
      ]) {
        shape.circle(0, 0, radius).fill({ color: COMPANY_COLORS.glow, alpha });
      }
      return disc(shape)
        .circle(0, 0, 0.78)
        .fill(COMPANY_COLORS.light)
        .circle(0, 0, 0.78)
        .stroke({ width: 0.12, color: COMPANY_COLORS.glow, alpha: 0.7 });
    },
    suppressed: () =>
      disc(new GraphicsContext()).circle(0, 0, 0.65).stroke({ width: 0.22, color: COMPANY_COLORS.warning }),
    lost: () => disc(new GraphicsContext()).circle(0, 0, 0.72).fill({ color: 0xffffff, alpha: 0.1 }),
  };
  /** Opacity of a sprite with nothing left to do this turn. */
  const SPENT_ALPHA = 0.55;
  /** A building still going up: fainter than a spent unit, like the panels' portrait of one. */
  const GHOST_ALPHA = 0.4;

  /**
   * The drawn entities, as two layers showing one at a time.
   *
   * There is no addressing anything here: the list is rebuilt from the world's state and the layer
   * with it. Entities are sparse enough that this costs less than tracking which ones moved, which
   * is what the overlay already concluded for the markers these sprites replace.
   */
  type DrawnEntities = {
    layer: Container;
    tokens: Container;
    sprites: Container;
    /** Geometry of the tokens, shared by every entity drawn at the same size. */
    tokenShapes: Map<number, GraphicsContext>;
    /** Geometry of a company, by state, shared by every counter. */
    companyShapes: Record<CompanyState, GraphicsContext>;
    strips: Map<number, GraphicsContext>;
    /** One texture per rank, shared across units and wrapped copies. */
    chevrons: Map<number, Texture>;
  };

  /** The token geometry for this side, centered on the origin, built once and reused. */
  const tokenShape = (drawn: DrawnEntities, layout: HexLayout, side: number): GraphicsContext => {
    const existing = drawn.tokenShapes.get(side);
    if (existing) {
      return existing;
    }
    const length = side * layout.size;
    const shape = new GraphicsContext()
      .roundRect(-length / 2, -length / 2, length, length, length * TOKEN_CORNER)
      .fill(0xffffff);
    drawn.tokenShapes.set(side, shape);
    return shape;
  };

  const FITTED: EntityPlacement = { scale: 1, x: 0, y: 0 };
  /** A frame of an entity's sprite, scaled to the hex it stands on, or placed on it beside another. */
  const entitySprite = (layout: HexLayout, texture: Texture, tint?: number, placement = FITTED): Sprite => {
    const { scale, x, y } = placement;
    const [width, height] = [layout.width, 2 * layout.size];
    const position = { x: (x / SPRITE_FRAME.width) * width, y: (y / SPRITE_FRAME.height) * height };
    const sprite = new Sprite({ texture, anchor: 0.5, position });
    // after the texture, which sizes the sprite to the texture's own dimensions
    sprite.setSize(scale * width, scale * height);
    if (tint !== undefined) {
      sprite.tint = tint;
    }
    return sprite;
  };

  /**
   * The strength row of a counter, laid out in the sprite's frame and scaled with it: the sprite is a
   * frame fitted to the hex, so a frame coordinate maps to the hex the same way for both.
   */
  const strengthRow = (drawn: DrawnEntities, layout: HexLayout, strength: EntityStrength): Container => {
    const { width, height, y, left, radius, pitch, lineHeight, perRow, strip } = COMPANY_LAYOUT;
    const row = new Container({ scale: { x: layout.width / width, y: (2 * layout.size) / height } });
    companyRows(companyStates(strength), perRow).forEach((line, index) => {
      const span = (line.length - 1) * pitch;
      const start = left === null ? -span / 2 : left - width / 2;
      const center = y + index * lineHeight - height / 2;
      if (strip) {
        let shape = drawn.strips.get(line.length);
        if (!shape) {
          shape = new GraphicsContext()
            .roundRect(-strip.padding, -strip.height / 2, span + 2 * strip.padding, strip.height, strip.corner)
            .fill({ color: 0x0c1a2c, alpha: 0.88 });
          drawn.strips.set(line.length, shape);
        }
        row.addChild(new Graphics({ context: shape, x: start, y: center }));
      }
      line.forEach((state, company) => {
        row.addChild(
          new Graphics({
            context: drawn.companyShapes[state],
            position: { x: start + company * pitch, y: center },
            scale: radius,
          }),
        );
      });
    });
    return row;
  };

  function shieldTexture(count: number): Texture {
    const canvas = document.createElement("canvas");
    canvas.width = canvas.height = 96;
    const ctx = canvas.getContext("2d")!;
    ctx.scale(2, 2);
    const metal = ctx.createLinearGradient(0, 0, 45.6, 16.8);
    const shield = rankShield(count);
    for (const [offset, color] of shield.stops) metal.addColorStop(offset, color);
    for (const { path, fill } of shield.layers) {
      ctx.fillStyle = fill === "metal" ? metal : fill;
      ctx.fill(new Path2D(path));
    }
    return Texture.from(canvas, true);
  }

  function insignia(drawn: DrawnEntities, layout: HexLayout, count: number, placement = FITTED): Sprite {
    let texture = drawn.chevrons.get(count);
    if (!texture) {
      texture = shieldTexture(count);
      drawn.chevrons.set(count, texture);
    }
    const { x, y, size } = CHEVRON_LAYOUT;
    const sx = layout.width / SPRITE_FRAME.width,
      sy = (2 * layout.size) / SPRITE_FRAME.height;
    const badge = new Sprite({
      texture,
      anchor: 0.5,
      x: (placement.x + placement.scale * x) * sx,
      y: (placement.y + placement.scale * y) * sy,
    });
    badge.setSize(size * sx, size * sy);
    return badge;
  }

  const drawEntities = (
    pixi: PixiContext,
    map: HexMapData,
    layout: HexLayout,
    textures: EntityTextures | null,
    entities: readonly MapEntity[],
  ): DrawnEntities => {
    const layer = new Container({ label: "map-entities", zIndex: ENTITIES_Z_INDEX });
    const tokens = layer.addChild(new Container({ label: "entity-tokens" }));
    const sprites = layer.addChild(new Container({ label: "entity-sprites", isRenderGroup: true }));
    const drawn: DrawnEntities = {
      layer,
      tokens,
      sprites,
      tokenShapes: new Map(),
      strips: new Map(),
      chevrons: new Map(),
      companyShapes: {
        active: COMPANY_SHAPES.active(),
        suppressed: COMPANY_SHAPES.suppressed(),
        lost: COMPANY_SHAPES.lost(),
      },
    };

    // drawn twice side by side to wrap around east-west, like the map under it
    const copiesX = [0, wrapBounds(layout, map).period];
    const ordered = inDrawOrder(entities);
    for (const x of copiesX) {
      const tokenCopy = tokens.addChild(new Container({ x }));
      const spriteCopy = sprites.addChild(new Container({ x }));
      // in draw order, so that a settlement overhanging its hex is overlapped by its southern neighbors
      for (const entity of ordered) {
        const position = hexCenter(layout, entityCoords(map.columns, entity.tile));
        if (entity.token) {
          tokenCopy.addChild(
            new Graphics({
              context: tokenShape(drawn, layout, entity.token.side),
              position,
              tint: entity.tint,
            }),
          );
        }
        if (!textures) {
          continue;
        }
        const frames = spriteTextures(textures, entity.sprite);
        if (!frames) {
          // no art for it: its token still says whose it is, zoomed out
          continue;
        }
        const { base, mark } = frames;
        const { placement } = entity;
        const parts = spriteCopy.addChild(new Container({ position }));
        parts.addChild(entitySprite(layout, entity.disabled ? greyTexture(base) : base, undefined, placement));
        if (mark) {
          // drawn white, so that tinting it gives the owner's color rather than a blend of the two
          parts.addChild(entitySprite(layout, mark, entity.disabled ? greyTint(entity.tint) : entity.tint, placement));
        }
        if (entity.strength) {
          parts.addChild(strengthRow(drawn, layout, entity.strength));
        }
        if (entity.chevrons) {
          parts.addChild(insignia(drawn, layout, entity.chevrons, placement));
        }
        if (entity.ghost) {
          parts.alpha = GHOST_ALPHA;
        } else if (entity.spent) {
          parts.alpha = SPENT_ALPHA;
        }
      }
    }

    pixi.world.addChild(layer);
    return drawn;
  };
</script>

<script lang="ts">
  type MapEntityRendererProps = {
    pixi: PixiContext;
    map: HexMapData;
    layout: HexLayout;
    /** What to draw on the tiles, with its colors already resolved. A new list redraws the layer. */
    entities: readonly MapEntity[];
    /** Steps everything back, for a lens to bring something else forward. */
    dimmed?: boolean;
  };
  const { pixi, map, layout, entities, dimmed = false }: MapEntityRendererProps = $props();

  let layer = $state.raw<Container | null>(null);
  $effect(() => {
    if (layer) {
      layer.alpha = dimmed ? DIMMED_ALPHA : 1;
    }
  });

  let textures = $state.raw<EntityTextures | null>(null);
  onMount(() => {
    loadEntityTextures().then(
      (loadedTextures) => (textures = loadedTextures),
      (error) => console.error("Failed to load the entity textures:", error),
    );
  });

  $effect(() => {
    const drawn = drawEntities(pixi, map, layout, textures, entities);
    layer = drawn.layer;

    // the sprites take over from the tokens once hexes are large enough on screen for their details
    const updateDetail = () => {
      const hexHeight = 2 * layout.size * pixi.world.scale.y;
      const fadeIn = (hexHeight - SPRITES_FADE_IN.from) / (SPRITES_FADE_IN.to - SPRITES_FADE_IN.from);
      const detail = Math.min(Math.max(fadeIn, 0), 1);
      drawn.sprites.alpha = detail;
      drawn.sprites.visible = detail > 0;
      drawn.tokens.alpha = 1 - detail;
      drawn.tokens.visible = detail < 1;
    };
    pixi.app.ticker.add(updateDetail);

    return () => {
      pixi.app.ticker.remove(updateDetail);
      layer = null;
      // the textures are shared, cached by PixiJS's `Assets`
      drawn.layer.destroy({ children: true });
      for (const texture of drawn.chevrons.values()) texture.destroy(true);
      for (const shape of [
        ...drawn.tokenShapes.values(),
        ...drawn.strips.values(),
        ...Object.values(drawn.companyShapes),
      ]) {
        shape.destroy();
      }
    };
  });
</script>
