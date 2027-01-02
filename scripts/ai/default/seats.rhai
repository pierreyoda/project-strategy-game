// Its settlements, each with a mayor who may change what things cost and do there.

// Every building it has or could have, as each of its settlements has them, for `template_of` to look up; and its
// outposts and what goes with them, which are of none.
fn catalogue(view) {
    let catalogue = #{};
    for settlement in view.settlements {
        catalogue[`${settlement.id}`] = by_id(view.templates_of(settlement.id));
    }
    catalogue[""] = by_id(view.templates_of(()));
    catalogue
}

fn by_id(templates) {
    let by_id = #{};
    for template in templates {
        by_id[template.id] = template;
    }
    by_id
}

// What a building of its own is, as its settlement has it: `templates` is the `catalogue`.
fn template_of(templates, building) {
    templates[`${building.settlement}`][building.template]
}

// A building it can have, as `settlement` would have it.
fn as_in(view, settlement, template) {
    view.templates_of(settlement).find(|own| own.id == template.id)
}

// The buildings it can have, for what there is to choose from and not for what they cost: that depends on where.
fn offered(view) {
    view.templates.filter(|template| template.unlocked > 0)
}

// Those `settlement` can have, as it would have them.
fn offered_in(view, settlement) {
    view.templates_of(settlement).filter(|template| template.unlocked > 0)
}

// The settlement a building on a tile would be of: that of its district, or else the nearest, the first of them when two
// are as near. `()` without any.
fn seat_for(view, tile) {
    let nearest = ();
    let least = 0;
    for settlement in view.settlements {
        if settlement.districts.some(|district| district.tile == tile) {
            return settlement.id;
        }
        let distance = view.distance(settlement.tile, tile);
        if nearest == () || distance < least || (distance == least && settlement.id < nearest) {
            nearest = settlement.id;
            least = distance;
        }
    }
    nearest
}
