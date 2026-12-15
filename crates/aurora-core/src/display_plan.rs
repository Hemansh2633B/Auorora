//! Validate a complete connector snapshot without borrowing live output objects.
use crate::{
    desktop::Rect,
    native::Connector,
    output::{Orientation, Topology},
};
use std::collections::{BTreeMap, BTreeSet};

pub type Timings = BTreeMap<String, Vec<(i32, i32, i32)>>;
#[derive(Debug)]
pub struct Plan {
    pub bounds: BTreeMap<String, Rect>,
    pub primary: String,
}

pub fn plan(
    generation: u64,
    current: u64,
    inventory: &Timings,
    outputs: &[Connector],
    primary: &str,
) -> Result<Plan, &'static str> {
    if generation != current {
        return Err("inventory changed");
    }
    if outputs.is_empty() || outputs.len() > 8 || outputs.len() != inventory.len() {
        return Err("proposal must describe the complete inventory");
    }
    let mut seen = BTreeSet::new();
    let mut topology = Topology::default();
    let mut bounds = BTreeMap::new();
    for o in outputs {
        if !crate::output::valid_name(&o.name) {
            return Err("invalid connector name");
        }
        let Some(modes) = inventory.get(&o.name) else {
            return Err("unknown connector");
        };
        if !seen.insert(&o.name) {
            return Err("duplicate connector");
        }
        let (w, h) = o.mode.split_once('x').ok_or("explicit mode required")?;
        let (w, h) = (
            w.parse::<u32>().map_err(|_| "bad width")?,
            h.parse::<u32>().map_err(|_| "bad height")?,
        );
        let refresh = o.refresh_mhz.ok_or("explicit refresh required")?;
        if !(1..=16384).contains(&w)
            || !(1..=16384).contains(&h)
            || !(1000..=1_000_000).contains(&refresh)
            || !modes.contains(&(w as i32, h as i32, refresh))
        {
            return Err("mode not in connector inventory");
        }
        let (Some(x), Some(y)) = (o.x, o.y) else {
            return Err("explicit position required");
        };
        if !(1..=4).contains(&o.scale) || !(0..32768).contains(&x) || !(0..32768).contains(&y) {
            return Err("invalid scale or position");
        }
        if !o.enabled {
            continue;
        }
        let (w, h) = if matches!(o.transform, Orientation::Left | Orientation::Right) {
            (h, w)
        } else {
            (w, h)
        };
        let r = Rect {
            x,
            y,
            width: w.div_ceil(o.scale.into()),
            height: h.div_ceil(o.scale.into()),
        };
        if x as u32 + r.width > 32768 || y as u32 + r.height > 32768 {
            return Err("desktop exceeds canvas limit");
        }
        topology
            .register(o.name.clone(), r, o.scale)
            .map_err(|_| "conflicting output bounds or invalid connector name")?;
        bounds.insert(o.name.clone(), r);
    }
    if !bounds.contains_key(primary) {
        return Err("primary output must be enabled");
    }
    Ok(Plan {
        bounds,
        primary: primary.to_owned(),
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    fn fixture(n: usize) -> (Timings, Vec<Connector>) {
        let mut inv = Timings::new();
        let mut heads = vec![];
        for i in 0..n {
            let name = format!("DP-{i}");
            inv.insert(name.clone(), vec![(1920, 1080, 59940)]);
            heads.push(Connector {
                name,
                x: Some(i as i32 * 960),
                y: Some(0),
                scale: 2,
                mode: "1920x1080".into(),
                refresh_mhz: Some(59940),
                ..Default::default()
            });
        }
        (inv, heads)
    }
    #[test]
    fn complete_layout_before_any_commit() {
        for n in [2, 3, 8] {
            let (i, h) = fixture(n);
            let p = plan(7, 7, &i, &h, "DP-0").unwrap();
            assert_eq!(p.bounds.len(), n);
            assert_eq!(p.bounds["DP-1"].width, 960);
        }
    }
    #[test]
    fn reject_whole_proposal() {
        let (i, heads) = fixture(2);
        for change in 0..9 {
            let mut h = heads.clone();
            match change {
                0 => h[1].scale = 0,
                1 => h[1].x = Some(900),
                2 => h[1].name = h[0].name.clone(),
                3 => h[1].refresh_mhz = Some(60000),
                4 => h[1].x = Some(32760),
                5 => h[1].name = "gone".into(),
                6 => h[0].enabled = false,
                7 => h.clear(),
                _ => h[1].mode = "1x1".into(),
            };
            assert!(plan(1, 1, &i, &h, "DP-0").is_err());
        }
        assert!(plan(1, 2, &i, &heads, "DP-0").is_err());
    }
}
