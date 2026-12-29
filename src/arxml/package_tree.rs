//! Minimal nested AR-PACKAGE renderer shared by the domain export writer.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use crate::export::escape;
use crate::model::SchemaVersion;

#[derive(Default)]
pub(crate) struct PackageTree {
    roots: BTreeMap<String, PackageNode>,
}

#[derive(Default)]
struct PackageNode {
    path: String,
    bodies: Vec<String>,
    children: BTreeMap<String, PackageNode>,
}

impl PackageTree {
    pub fn push(&mut self, path: &str, body: impl Into<String>) {
        let segments: Vec<&str> = path
            .split('/')
            .filter(|segment| !segment.is_empty())
            .collect();
        if segments.is_empty() {
            return;
        }
        let body = body.into();
        if body.trim().is_empty() {
            return;
        }
        let full_path = format!("/{}", segments.join("/"));
        let mut siblings = &mut self.roots;
        let mut current_path = String::new();
        for segment in segments {
            current_path = format!("{current_path}/{segment}");
            let node = siblings
                .entry(segment.to_string())
                .or_insert_with(|| PackageNode {
                    path: current_path.clone(),
                    ..Default::default()
                });
            if node.path == full_path {
                node.bodies.push(body.clone());
            }
            siblings = &mut node.children;
        }
    }

    pub fn render(&self, schema: SchemaVersion, comment: &str) -> String {
        let mut out = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!--{comment}-->\n\
             <AUTOSAR xmlns=\"http://autosar.org/schema/r4.0\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" xsi:schemaLocation=\"http://autosar.org/schema/r4.0 {}\">\n    <AR-PACKAGES>\n",
            schema.file()
        );
        for (name, node) in &self.roots {
            render_package(name, node, 3, &mut out);
        }
        out.push_str("    </AR-PACKAGES>\n</AUTOSAR>\n");
        out
    }
}

fn render_package(name: &str, node: &PackageNode, depth: usize, out: &mut String) {
    let pad = " ".repeat(depth * 2);
    let inner = " ".repeat(depth * 2 + 2);
    let _ = writeln!(out, "{pad}<AR-PACKAGE>");
    let _ = writeln!(out, "{inner}<SHORT-NAME>{}</SHORT-NAME>", escape(name));
    if !node.bodies.is_empty() {
        let _ = writeln!(out, "{inner}<ELEMENTS>");
        for body in &node.bodies {
            out.push_str(body.trim_end());
            out.push('\n');
        }
        let _ = writeln!(out, "{inner}</ELEMENTS>");
    }
    if !node.children.is_empty() {
        let _ = writeln!(out, "{inner}<AR-PACKAGES>");
        for (child_name, child) in &node.children {
            render_package(child_name, child, depth + 2, out);
        }
        let _ = writeln!(out, "{inner}</AR-PACKAGES>");
    }
    let _ = writeln!(out, "{pad}</AR-PACKAGE>");
}
