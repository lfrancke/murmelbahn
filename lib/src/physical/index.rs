use crate::app::BillOfMaterials as AppBillOfMaterials;
use crate::app::course::SavedCourse;
use crate::physical::BillOfMaterials;

/// Physical parts lists of many courses, kept in memory so serving them
/// needs no parsing.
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
    /// Pieces this version has no part for. They are not in `bom`, so an
    /// inventory that covers `bom` still cannot build the course.
    pub unknown: i32,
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
        let app_bom = AppBillOfMaterials::from(course.course);
        let unknown = app_bom.unknown_tiles();
        let Ok(bom) = BillOfMaterials::try_from(app_bom) else {
            return false;
        };
        let pieces: i32 = bom.elements.values().sum();
        self.courses.push(IndexedCourse {
            code: code.to_string(),
            title,
            bom,
            pieces: pieces + unknown,
            unknown,
        });
        true
    }
}
