# PoE2 loot filters

Tools > Loot filter customises NeverSink's MIT filter. Settings are global, independent of builds
and build Undo. The source is pinned to 1.0.0a (NeverSink's stable handmade tiering, not a live
economy feed). No account upload.

Read `get_loot_filter` first: it gives settings, detected build fit, active `changes` summary,
`endgame_weapon_classes`, and groups with exact `type` and `tier` ids, a `section` id matching the
editor, shown state, real look, item count and up to five BaseTypes.
Use `section` (currency, uniques, waystones, fragments, gems, socketables, jewels, flasks, gold,
endgame_rares, campaign, other) and BaseTypes together when finding an item such as Exalted Orb.
Change only what the player asked with `set_loot_filter`. It validates values and the UI refreshes
immediately (and displays every active edit in the **Changes** view).

- “Why does this item show?” / “Hide this item”: call `test_loot_filter_item` with the pasted PoE2
  item text (`Ctrl+C` in game) to see whether it is `Show` or `Hide` and which exact rule or
  `$type|$tier` matched it.
- “Hide all rare Staves / Wands / Armour bases in endgame”: use `endgame_hide`, e.g.
  `endgame_hide: {rare_weapons: ["Staves", "Wands"], rare_armours: ["ar"]}` (or `crafting_weapons`
  / `crafting_armours` for Normal/Magic). This activates NeverSink's built-in endgame conditional
  hiders while preserving socketed/quality salvageables.
- “Show/hide specific rare BaseTypes”: use `rare_bases` mapping exact BaseType names to `"a"`,
  `"b"`, `"c"`, `"d"`, `"untiered"`, `"hide"`, or `null` (reset to default), e.g.
  `rare_bases: {"Roaring Staff": "hide", "Bolting Quarterstaff": "a"}`. This rewrites NeverSink's
  endgame rare (`$type->rr*`) and tiered (`$type->ut->*`) BaseType lists directly.
- “Fit endgame gear to my build”: set `build_fit` weapons/armours plus `endgame_fit` presets:
  `enabled`, `prioritize_selected`, `highlight_weapons`, `show_any_t4_t5`, `show_best_other_classes`,
  `hide_crafting_below_82`, `only_best_basetypes`, `hide_untiered_rares`, `hide_untiered_magics`.
- “I'm playing SSF, keep crafting mats even on Very Strict”: set `ssf: {enabled: true,
  keep_crafting_currency: true, keep_runes: true, keep_salvageable: true, keep_league_mats: true,
  hide_chancing_bases: true}`.
  This keeps self-crafting essentials visible (Transmutes, Augs, shards, Runes, salvageables,
  essences/catalysts/omens) and hides economy chancing bases while higher strictness hides junk gear.
- “Hide all magic rings”: `rules: {add: [{name: "Hide magic rings", action: "hide", classes:
  ["Rings"], rarity: "Magic"}]}`. Use real English Class and BaseType names. Arrays are OR within
  one condition; separate conditions are AND. Rules run in list order, before NeverSink's blocks.
- “Make exalts louder”: find the currency tier containing Exalted Orb. To change the whole tier,
  patch `tiers: {"currency|<tier>": {sound: {id: 2, volume: 300}}}`. To affect only exalts, add a
  Show or Highlight rule with `base_types: ["Exalted Orb"]` and that sound in `look`.
- “Show only my campaign weapon type”: set `build_fit` with `enabled: true` and the detected
  weapons and armours (let the player adjust them). This affects tagged campaign weapon/armour rules
  only; selected types get a larger label and keep the source filter's Show/Hide state.
- “Highlight this base”: add a Highlight rule. Its default look is large text, white border, beam
  and minimap star; explicit `look` fields override these defaults.

Strictness is 0–6, default 2 (Semi-strict). Very strict and above hide too much while levelling.
Styles: default, darkmode, vaal, aura, cobalt, mythic, zen. Keep custom sounds out.

A tier override uses `type|tier`, applies to all blocks sharing those tags, and can set `show`,
`text`, `border`, `background` (four RGBA integers 0–255), `font_size` (18–45), `beam` ({colour,
temporary}), `icon` ({size 0–2, colour, shape}), and `sound` ({id 1–16, volume 0–300}). Effects also
take `"none"`; null resets a field or a whole tier to the source. Rules use the same fields inside
`look`, with optional rarity and min_item_level. Filter strings have no escaping: rule names,
BaseType and Class values cannot contain quotes or backslashes. Use `rules.add`, `rules.replace` (by existing name)
or `rules.remove` (names), or an ordered array to replace the whole list. Preserve unrelated rules.

Call `save_loot_filter` only when asked to save/install; give an absolute .filter path for Save as,
or omit it for the detected/remembered game folder. If missing, ask the player to use Choose folder
in the tab. Tell them: Options → Game → Item Filter, select the filter, then reload. Never use
OnlineFilters. The saved header includes NeverSink's MIT notice and PoB Redux credit.
