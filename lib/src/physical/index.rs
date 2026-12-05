use crate::app::BillOfMaterials as AppBillOfMaterials;
use crate::app::course::SavedCourse;
use crate::physical::{BillOfMaterials, Element};
use serde::Serialize;
use std::collections::HashMap;

/// Physical parts lists of many courses, kept in memory so checking an
/// inventory against all of them needs no parsing.
#[derive(Default)]
pub struct CourseIndex {
    courses: Vec<IndexedCourse>,
}

pub struct IndexedCourse {
    pub code: String,
    pub title: String,
    pub bom: BillOfMaterials,
    /// Pieces in the course, for sorting and display.
    pub pieces: i32,
}

/// A course checked against an inventory.
#[derive(Debug, Serialize)]
pub struct CourseMatch {
    pub code: String,
    pub title: String,
    pub pieces: i32,
    /// Parts the inventory lacks for this course, empty when it can be built.
    pub missing: HashMap<Element, i32>,
    pub missing_total: i32,
}

#[derive(Debug, Serialize)]
pub struct InventoryReport {
    pub buildable: Vec<CourseMatch>,
    /// Courses that miss only a few parts, fewest missing first.
    pub almost: Vec<CourseMatch>,
    pub courses_checked: usize,
}

impl CourseIndex {
    pub fn courses(&self) -> &[IndexedCourse] {
        &self.courses
    }

    pub fn len(&self) -> usize {
        self.courses.len()
    }

    pub fn is_empty(&self) -> bool {
        self.courses.is_empty()
    }

    /// Adds a course. Courses whose parts cannot all be mapped to physical
    /// elements are left out, and so is a code already in the index.
    pub fn add(&mut self, code: &str, course: SavedCourse) -> bool {
        if self.courses.iter().any(|c| c.code == code) {
            return false;
        }
        let title = course.course.meta_data().title.trim().to_string();
        let Ok(bom) = BillOfMaterials::try_from(AppBillOfMaterials::from(course.course)) else {
            return false;
        };
        let pieces = bom.elements.values().sum();
        self.courses.push(IndexedCourse {
            code: code.to_string(),
            title,
            bom,
            pieces,
        });
        true
    }

    /// Checks every course against `have`. Courses missing at most
    /// `max_missing` parts in total are listed as almost buildable.
    pub fn check(&self, have: &BillOfMaterials, max_missing: i32) -> InventoryReport {
        let mut buildable = Vec::new();
        let mut almost = Vec::new();
        for course in &self.courses {
            let missing: HashMap<Element, i32> = have
                .subtract(&course.bom)
                .elements
                .into_iter()
                .filter(|(_, n)| *n < 0)
                .map(|(e, n)| (e, -n))
                .collect();
            let missing_total = missing.values().sum();
            let m = CourseMatch {
                code: course.code.clone(),
                title: course.title.clone(),
                pieces: course.pieces,
                missing,
                missing_total,
            };
            if missing_total == 0 {
                buildable.push(m);
            } else if missing_total <= max_missing {
                almost.push(m);
            }
        }
        buildable.sort_by_key(|m| std::cmp::Reverse(m.pieces));
        almost.sort_by_key(|m| (m.missing_total, std::cmp::Reverse(m.pieces)));
        InventoryReport {
            buildable,
            almost,
            courses_checked: self.courses.len(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn corpus() -> CourseIndex {
        let mut index = CourseIndex::default();
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/test-data");
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.extension().is_none_or(|e| e != "course") {
                continue;
            }
            let code = path.file_stem().unwrap().to_string_lossy().to_string();
            if let Ok(course) = SavedCourse::from_path(&path) {
                index.add(&code, course);
            }
        }
        index
    }

    #[test]
    fn a_course_is_buildable_from_its_own_parts() {
        let index = corpus();
        let Some(course) = index.courses.first() else {
            eprintln!("tests/test-data not present, skipping");
            return;
        };
        let report = index.check(&course.bom, 0);
        assert!(report.buildable.iter().any(|m| m.code == course.code));
    }

    #[test]
    fn missing_parts_are_listed() {
        let index = corpus();
        let Some(course) = index.courses.iter().find(|c| c.pieces > 10) else {
            eprintln!("tests/test-data not present, skipping");
            return;
        };
        let mut short = course.bom.clone();
        let (element, count) = short
            .elements
            .iter_mut()
            .find(|(_, n)| **n > 0)
            .expect("a part");
        *count -= 1;
        let element = element.clone();
        let report = index.check(&short, 1);
        let m = report
            .almost
            .iter()
            .find(|m| m.code == course.code)
            .expect("listed as almost buildable");
        assert_eq!(m.missing.get(&element), Some(&1));
        assert_eq!(m.missing_total, 1);
    }
}
