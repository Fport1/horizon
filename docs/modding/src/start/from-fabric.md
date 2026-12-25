# Coming from Fabric

A quick translation for porting a Fabric mod. Horizon runs no Java: the content of a mod can be converted, its code is
rewritten. Each row names what a real port used; the page a row links to has the rules.

## Which kind of mod

| Your mod | Make it |
|---|---|
| Blocks, items, recipes, loot, tags, biomes, sounds | A [content mod](../how-to/content-mods.md): files only |
| Any Java behaviour | A [WebAssembly mod](first-wasm-mod.md): players need no compiler |
| Mixins with no hook in their place | A [native mod](first-mod.md), built against one exact game |

Start with WebAssembly. The same source builds natively later, and content and code go in one `.hmod`.

## Names and layout

| Fabric | Horizon |
|---|---|
| `fabric.mod.json` | [`horizon-mod.toml`](../reference/manifest.md) |
| One mod with several namespaces | `namespaces = [...]` in the manifest: keep the ids your worlds already have |
| `ModInitializer.onInitialize` | `Hooks::register` |
| `Registry.register(BLOCK, id, new Block(...))` | `data/<ns>/horizon/block/<name>.json`, with a vanilla `template` |
| `Registry.register(ITEM, ...)`, creative tabs, effects, potions | `horizon/item/`, `creative_tab/`, `mob_effect/`, `potion/` |
| `EntityType.Builder` | `horizon/entity_type/<name>.json` for a mob or thrown item, `declare_general_entity` for the rest |
| A `static final Block` you compare with | `registrar.block_key("ns:name")`, kept in a `OnceLock` |

## Behaviour

| Fabric | Horizon |
|---|---|
| A `Block` subclass's `useItemOn`, `useWithoutItem` | `BlockPart::use_item_on`, `use_without_item` |
| An `Item` subclass's `use`, `useOn` | `ItemPart::use_item`, `use_on` |
| `FabricBlockEntityTypeBuilder` | `registrar.block_entity_type("ns:name").blocks(&[...]).build()` |
| `saveAdditional`, `loadAdditional` | Nothing: the saved compound is the state. Read `entity.data(host)`, write `merge_data` or `replace_data` |
| `getUpdateTag` | `BlockEntityPart::block_entity_update_tag` |
| `preRemoveSideEffects` | `BlockEntityPart::pre_remove_side_effects` |
| `RandomizableContainerBlockEntity` with a chest menu | `registrar.block_container(&block, ModContainer { slots: 27, menu: Some("minecraft:generic_9x3".into()), .. })` |
| `startOpen`, `stopOpen` | `Hooks::mod_container_viewers` |
| `BlockEntityRenderer` | `BlockEntityPart::block_entity_submit` |
| `AttachmentRegistry` | `AttachmentType` with a codec |
| `new RangedAttribute(...)` | `registrar.declare_attribute(...)` |
| A mixin that raises an attribute's maximum | `registrar.widen_attribute_bounds(...)` |
| `ServerTickEvents`, `ServerLifecycleEvents` | `Hooks::server_tick`, `server_started` |
| `player.displayClientMessage(text, true)` | `player.action_bar(host, text)` |
| `registry.addAlias(old, new)`, a mixin on the data fixer | [`world_import`](../how-to/content-mods.md#worlds-saved-by-older-versions-or-by-the-java-build) |

## What catches a port out

- **A block entity part is a block part too.** `block_entity_part` attaches both; a `block_part` call with the same part is
  refused as attached twice.
- **Declare every block entity type before opening a real world.** A block entity of a type the game does not know is not
  kept when its chunk is saved. Work on copies.
- **An effect or item that names your own attribute** stops the start until code declares the attribute.
- **A required entry missing from a vanilla tag drops the whole tag.** One villager trade left out of the package takes
  every vanilla trade of its level with it. Ship the entry, or mark it `"required": false`.
- **Rotations use degrees and a pivot.** `PoseStack.translate`, `rotate`, `translate` back is one `rotate_about(axis, degrees, pivot)`.
- **Texture coordinates run to 16** whatever the texture's size, as in a block model.
- **NBT keys are UTF-16.** Look one up with `data.get(&"name".into())`, and read floats with `f32::from_bits`.
- **Removing a block entity runs without a `Host`.** Learn the item keys you need in `server_started`.
- **Pin one game build** in `[package.metadata.horizon] sdk`, and move it on purpose.

## A block entity, whole

A plate that holds one item, saved under `item` as its Java class did:

```rust,ignore
struct Plate;

#[mod_api::horizon_part]
impl BlockPart for Plate {
    fn use_without_item(
        &self,
        host: &mut dyn ServerHost,
        event: &mut UseWithoutItemEvent<'_>,
    ) -> Option<InteractionResult> {
        let click = event.click;
        let level = host.player(click.player)?.level(host)?;
        let plate = host.block_entity(level, click.pos)?;
        let mut data = plate.data(host)?;
        let Some(Tag::Compound(saved)) = data.remove(&"item".into()) else { return None };
        let item = ItemStack::from_nbt(host, &saved)?;
        if !plate.replace_data(host, data).unwrap_or(false) {
            return Some(InteractionResult::Fail);
        }
        let [x, y, z] = click.pos.map(|c| f64::from(c) + 0.5);
        let _ = level.spawn_item(host, x, y, z, item, 10);
        Some(InteractionResult::SuccessServer)
    }
}

#[mod_api::horizon_part]
impl BlockEntityPart for Plate {
    fn block_entity_update_tag(&self, event: &mut BlockEntityUpdateTagEvent<'_>) -> Option<Compound> {
        Some(event.entity.nbt.clone())
    }
}

// In Hooks::register:
let kind = registrar.block_entity_type("kitchen:plate").blocks(&["kitchen:plate"]).build();
registrar.block_entity_part(&kind, Plate).expect("kitchen:plate");
```
