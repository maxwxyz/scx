// Written for solidcorex. Apache-2.0.
//! What stands in each kind of XT node, in order (Annex F, §F.3.4 to §F.3.6).
//!
//! A layout is a line of fields: a name and a letter for its type, with a count in brackets for
//! an array and empty brackets for one whose length the node states. The names are the ones a
//! file's own schema refers to.

use std::borrow::Cow;

/// What one value of a field is in the file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Type {
    /// An unsigned byte, a character or a logical.
    Byte,
    /// A signed 16-bit integer.
    Short,
    /// A signed 32-bit integer.
    Int,
    /// The number of another node.
    Pointer,
    /// So many `f64`.
    Reals(usize),
}

impl Type {
    /// The type of a letter (§F.3.1, "Field types").
    pub(super) fn of(letter: &str) -> Option<Self> {
        Some(match letter {
            "u" | "c" | "l" => Self::Byte,
            "n" | "w" => Self::Short,
            "d" | "t" => Self::Int,
            "p" => Self::Pointer,
            "f" => Self::Reals(1),
            "i" => Self::Reals(2),
            "v" | "h" => Self::Reals(3),
            "b" => Self::Reals(6),
            _ => return None,
        })
    }

    /// The fewest bytes one value takes.
    pub(super) const fn size(self) -> usize {
        match self {
            Self::Byte => 1,
            Self::Short | Self::Pointer => 2,
            Self::Int => 4,
            Self::Reals(n) => 8 * n,
        }
    }
}

/// How many values a field has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Count {
    /// So many.
    Fixed(usize),
    /// As many as the node states.
    Stated,
}

/// One field of a node.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Field {
    pub(super) name: Cow<'static, str>,
    pub(super) of: Type,
    pub(super) count: Count,
}

/// The fields of one kind of node.
pub(super) type Layout = Vec<Field>;

/// The node kinds the reader looks into.
pub(super) mod kind {
    pub(crate) const BODY: u16 = 12;
    pub(crate) const SHELL: u16 = 13;
    pub(crate) const FACE: u16 = 14;
    pub(crate) const LOOP: u16 = 15;
    pub(crate) const EDGE: u16 = 16;
    pub(crate) const FIN: u16 = 17;
    pub(crate) const VERTEX: u16 = 18;
    pub(crate) const REGION: u16 = 19;
    pub(crate) const POINT: u16 = 29;
    pub(crate) const LINE: u16 = 30;
    pub(crate) const CIRCLE: u16 = 31;
    pub(crate) const ELLIPSE: u16 = 32;
    pub(crate) const INTERSECTION: u16 = 33;
    pub(crate) const VERTICES: u16 = 45;
    pub(crate) const PLANE: u16 = 50;
    pub(crate) const CYLINDER: u16 = 51;
    pub(crate) const CONE: u16 = 52;
    pub(crate) const SPHERE: u16 = 53;
    pub(crate) const TORUS: u16 = 54;
    pub(crate) const BLEND: u16 = 56;
    pub(crate) const BLEND_BOUND: u16 = 59;
    pub(crate) const OFFSET: u16 = 60;
    pub(crate) const SWEPT: u16 = 67;
    pub(crate) const SPUN: u16 = 68;
    pub(crate) const POINTERS: u16 = 74;
    pub(crate) const ATTRIBUTE_KIND: u16 = 80;
    pub(crate) const ATTRIBUTE: u16 = 81;
    pub(crate) const INTEGERS: u16 = 82;
    pub(crate) const FOREIGN_SURFACE: u16 = 120;
    pub(crate) const B_SURFACE: u16 = 124;
    pub(crate) const NURBS_SURFACE: u16 = 126;
    pub(crate) const MULTIPLICITIES: u16 = 127;
    pub(crate) const KNOTS: u16 = 128;
    pub(crate) const FOREIGN_CURVE: u16 = 130;
    pub(crate) const TRIMMED: u16 = 133;
    pub(crate) const B_CURVE: u16 = 134;
    pub(crate) const NURBS_CURVE: u16 = 136;
    pub(crate) const SURFACE_CURVE: u16 = 137;
    pub(crate) const PARTS: u16 = 176;
    pub(crate) const POLYLINE: u16 = 200;
    pub(crate) const MESH: u16 = 201;

    /// Whether the reader looks into nodes of this kind. The others are passed over.
    pub(crate) const fn is_kept(kind: u16) -> bool {
        matches!(
            kind,
            BODY..=REGION
                | POINT..=INTERSECTION
                | VERTICES
                | PLANE..=TORUS
                | BLEND
                | BLEND_BOUND
                | OFFSET
                | SWEPT
                | SPUN
                | POINTERS
                | ATTRIBUTE_KIND..=INTEGERS
                | FOREIGN_SURFACE
                | B_SURFACE
                | NURBS_SURFACE..=KNOTS
                | FOREIGN_CURVE
                | TRIMMED
                | B_CURVE
                | NURBS_CURVE
                | SURFACE_CURVE
                | PARTS
                | POLYLINE
                | MESH
        )
    }
}

/// What every curve and surface starts with.
const GEOMETRY: &str = "node_id:d attributes_groups:p owner:p next:p previous:p \
                        geometric_owner:p sense:c ";

/// The fields of a kind of node, for the schema the reference describes (32101); `None` for a
/// kind it does not describe.
pub(super) fn layout(kind: u16) -> Option<Layout> {
    let geometry = matches!(kind, 30..=33 | 50..=54 | 56 | 59 | 60 | 67 | 68 | 124 | 133 | 134 | 137 | 200 | 201);
    let own = match kind {
        10 => {
            "highest_node_id:d attributes_groups:p attribute_chains:p list:p surface:p curve:p \
             point:p mesh:p polyline:p key:p res_size:f res_linear:f ref_instance:p next:p \
             previous:p state:u owner:p type:u sub_instance:p mesh_offset_data:p"
        }
        11 => {
            "node_id:d attributes_groups:p type:u part:p transform:p assembly:p next_in_part:p \
             prev_in_part:p next_of_part:p prev_of_part:p"
        }
        kind::BODY => {
            "highest_node_id:d attributes_groups:p attribute_chains:p surface:p curve:p point:p \
             mesh:p polyline:p key:p res_size:f res_linear:f ref_instance:p next:p previous:p \
             state:u owner:p body_type:u nom_geom_state:u shell:p boundary_surface:p \
             boundary_curve:p boundary_point:p boundary_mesh:p boundary_polyline:p region:p \
             edge:p vertex:p index_map_offset:d index_map:p node_id_index_map:p \
             schema_embedding_map:p mesh_offset_data:p"
        }
        kind::SHELL => {
            "node_id:d attributes_groups:p body:p next:p face:p edge:p vertex:p region:p \
             front_face:p"
        }
        kind::FACE => {
            "node_id:d attributes_groups:p tolerance:f next:p previous:p loop:p shell:p surface:p \
             sense:c next_on_surface:p previous_on_surface:p next_front:p previous_front:p \
             front_shell:p"
        }
        kind::LOOP => "node_id:d attributes_groups:p fin:p face:p next:p",
        kind::EDGE => {
            "node_id:d attributes_groups:p tolerance:f fin:p previous:p next:p curve:p \
             next_on_curve:p previous_on_curve:p owner:p"
        }
        kind::FIN => {
            "attributes_groups:p loop:p forward:p backward:p vertex:p other:p edge:p curve:p \
             next_at_vx:p sense:c"
        }
        kind::VERTEX => {
            "node_id:d attributes_groups:p fin:p previous:p next:p point:p tolerance:f owner:p"
        }
        kind::REGION => {
            "node_id:d attributes_groups:p body:p next:p previous:p shell:p type:c"
        }
        kind::POINT => "node_id:d attributes_groups:p owner:p next:p previous:p pvec:v",
        kind::LINE => "pvec:v direction:v",
        kind::CIRCLE => "centre:v normal:v x_axis:v radius:f",
        kind::ELLIPSE => "centre:v normal:v x_axis:v major_radius:f minor_radius:f",
        kind::INTERSECTION => "surface:p[2] chart:p start:p end:p intersection_data:p",
        40 => {
            "base_parameter:f base_scale:f chart_count:d chordal_error:f angular_error:f \
             parameter_error:f[2] hvec:h[]"
        }
        41 => "type:c hvec:h[]",
        kind::VERTICES => "vertices:f[]",
        kind::PLANE => "pvec:v normal:v x_axis:v",
        kind::CYLINDER => "pvec:v axis:v radius:f x_axis:v",
        kind::CONE => "pvec:v axis:v radius:f sin_half_angle:f cos_half_angle:f x_axis:v",
        kind::SPHERE => "centre:v radius:f axis:v x_axis:v",
        kind::TORUS => "centre:v axis:v major_radius:f minor_radius:f x_axis:v",
        kind::BLEND => {
            "blend_type:c surface:p[2] spine:p range:f[2] thumb_weight:f[2] boundary:p[2] start:p \
             end:p"
        }
        kind::BLEND_BOUND => "boundary:n blend:p",
        kind::OFFSET => "check:c true_offset:l surface:p offset:f scale:f",
        kind::SWEPT => "section:p sweep:v scale:f",
        kind::SPUN => {
            "profile:p base:v axis:v start:v end:v start_param:f end_param:f x_axis:v scale:f"
        }
        70 => {
            "node_id:d list_type:u notransmit:l owner:p next:p previous:p list_length:d \
             block_length:d size_of_entry:d finger_index:d finger_block:p list_block:p"
        }
        kind::POINTERS => "n_entries:d index_map_offset:d next_block:p entries:p[]",
        79 => "string:c[]",
        kind::ATTRIBUTE_KIND => {
            "next:p identifier:p type_id:d actions:u[8] field_names:p legal_owners:l[14] \
             fields:u[]"
        }
        kind::ATTRIBUTE => {
            "node_id:d definition:p owner:p next:p previous:p next_of_type:p previous_of_type:p \
             fields:p[]"
        }
        kind::INTEGERS => "values:d[]",
        83 => "values:f[]",
        84 | 207 => "values:c[]",
        85..=87 | 89 => "values:v[]",
        88 => "values:t[]",
        90 => {
            "node_id:d attributes_groups:p owner:p next:p previous:p type:u first_member:p"
        }
        91 => {
            "dummy_node_id:d owning_group:p owner:p next:p previous:p next_member:p \
             previous_member:p"
        }
        98 => "values:w[]",
        99 => "names:p[]",
        100 => {
            "node_id:d owner:p next:p previous:p rotation_matrix:f[9] translation_vector:v scale:f \
             flag:d perspective_vector:v precision:p"
        }
        101 => {
            "assembly:p attribute:p body:p transform:p surface:p curve:p point:p mesh:p polyline:p \
             alive:l attrib_def:p highest_id:d current_id:d index_map_offset:d index_map:p \
             schema_embedding_map:p mesh_offset_data:p"
        }
        102 => "string:c[]",
        kind::B_SURFACE | kind::B_CURVE => "nurbs:p data:p",
        125 => {
            "original_uint:i original_vint:i extended_uint:i extended_vint:i self_int:u \
             original_u_start:c original_u_end:c original_v_start:c original_v_end:c \
             extended_u_start:c extended_u_end:c extended_v_start:c extended_v_end:c \
             analytic_form_type:c swept_form_type:c spun_form_type:c blend_form_type:c \
             analytic_form:p swept_form:p spun_form:p blend_form:p"
        }
        kind::NURBS_SURFACE => {
            "u_periodic:l v_periodic:l u_degree:n v_degree:n n_u_vertices:d n_v_vertices:d \
             u_knot_type:u v_knot_type:u n_u_knots:d n_v_knots:d rational:l u_closed:l v_closed:l \
             surface_form:u vertex_dim:n bspline_vertices:p u_knot_mult:p v_knot_mult:p u_knots:p \
             v_knots:p"
        }
        kind::MULTIPLICITIES => "mult:n[]",
        kind::KNOTS => "knots:f[]",
        kind::TRIMMED => "basis_curve:p point_1:v point_2:v parm_1:f parm_2:f",
        135 => "self_int:u analytic_form:p",
        kind::NURBS_CURVE => {
            "degree:n n_vertices:d vertex_dim:n n_knots:d knot_type:u periodic:l closed:l \
             rational:l curve_form:u bspline_vertices:p knot_mult:p knots:p"
        }
        kind::SURFACE_CURVE => "surface:p b_curve:p original:p tolerance_to_original:f",
        141 => "owner:p next:p previous:p shared_geometry:p",
        163 => "axis_pt:v axis_dir:v hand:c turns:i pitch:f gap:f tol:f",
        kind::PARTS => {
            "n_entries:d index_map_offset:d index_map:p schema_embedding_map:p mesh_offset_data:p \
             entries:p[]"
        }
        184 => "axis_pt:v axis_dir:v point:v hand:c turns:i pitch:f tol:f",
        kind::POLYLINE => "data:p",
        kind::MESH => {
            "mesh_box:b transform:p rcv_key:p rcv_index:d psm_imesh:p pff_imesh:p"
        }
        204 => "uv_type:u values:f[]",
        205 => "values:d[]",
        206 => {
            "mesh_index_map:p schema_data:p schema_data_offset_high:d schema_data_offset_low:d"
        }
        _ => return None,
    };
    let start = if geometry { GEOMETRY } else { "" };
    start
        .split_whitespace()
        .chain(own.split_whitespace())
        .map(field)
        .collect()
}

/// One field of a layout line.
fn field(text: &'static str) -> Option<Field> {
    let (name, rest) = text.split_once(':')?;
    let (letter, count) = match rest.split_once('[') {
        None => (rest, Count::Fixed(1)),
        Some((letter, "]")) => (letter, Count::Stated),
        Some((letter, n)) => (letter, Count::Fixed(n.strip_suffix(']')?.parse().ok()?)),
    };
    Some(Field {
        name: Cow::Borrowed(name),
        of: Type::of(letter)?,
        count,
    })
}

#[cfg(test)]
mod tests {
    use super::{Count, kind, layout};

    #[test]
    fn every_layout_reads_and_only_its_last_field_has_a_stated_length() {
        let all: Vec<_> = (0..=300).filter_map(|k| Some((k, layout(k)?))).collect();
        assert_eq!(all.len(), 62);
        for (kind, fields) in &all {
            let (last, others) = fields.split_last().unwrap();
            assert!(others.iter().all(|f| f.count != Count::Stated), "{kind}");
            assert!(!last.name.is_empty());
        }
        let geometry = |k| layout(k).unwrap()[6].name == "sense";
        assert!([30, 33, 50, 60, 124, 137, 201].into_iter().all(geometry));
        // The kinds looked into are described, but for geometry a schema has to describe.
        for k in (0..=300).filter(|&k| kind::is_kept(k)) {
            let foreign = [kind::FOREIGN_SURFACE, kind::FOREIGN_CURVE].contains(&k);
            assert_eq!(layout(k).is_none(), foreign, "{k}");
        }
    }
}
