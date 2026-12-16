//! The published exercises also supply the practice editor and its reference timelines.
use crate::animation::{Timeline, compile};

pub struct Lesson {
    pub section: &'static str,
    pub title: &'static str,
    pub intro: &'static str,
    pub task: &'static str,
    pub example: &'static str,
    pub answer: String,
    pub goal: Timeline,
}

pub fn lessons() -> Result<Vec<Lesson>, String> {
    let mut list = Vec::new();
    for section in include_str!("../../../TUTORIAL.md").split("\n## ").skip(1) {
        let (heading, body) = section.split_once('\n').ok_or("Missing section title")?;
        for entry in body.split("### ").skip(1) {
            let (title, body) = entry.split_once('\n').ok_or("Missing lesson title")?;
            let (intro, body) = body.split_once("```text\n").ok_or("Missing example")?;
            let (example, body) = body.split_once("\n```").ok_or("Unclosed example")?;
            let (task, edit) = body
                .trim()
                .strip_prefix("**Try it** ")
                .and_then(|s| s.split_once("\n\n**Answer** Replace `"))
                .ok_or("Missing exercise")?;
            let (from, to) = edit
                .trim()
                .strip_suffix("`.")
                .and_then(|s| s.split_once("` with `"))
                .ok_or("Missing answer")?;
            if example.matches(from).count() != 1 {
                return Err(format!("Ambiguous exercise in {title}"));
            }
            let answer = example.replace(from, to);
            let goal = compile(&answer).map_err(|e| format!("{title} · {e}"))?;
            list.push(Lesson {
                section: heading,
                title,
                intro: intro.trim(),
                task,
                example,
                answer,
                goal,
            });
        }
    }
    if list.is_empty() {
        return Err("Missing tutorial lessons".into());
    }
    Ok(list)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn published_exercises_have_distinct_solutions() -> Result<(), String> {
        let course = lessons()?;
        assert_eq!(course.len(), 17);
        for lesson in course {
            assert_ne!(compile(lesson.example)?, lesson.goal, "{}", lesson.title);
        }
        Ok(())
    }
}
