//! Save data: which plots one owns, what stands on them, and the job that is under way.
//!
//! A job is saved as the build it starts from, the build it is for, and the work-minute it has reached. The steps are worked out
//! again from those two builds (`stages::plan` is deterministic), so nothing is saved twice. Plots are kept in a sorted map, so the
//! text is the same every time for the same game. Every field has a default, so older or smaller saves still load.

use crate::plots::Plot;
use crate::shells::{Build, Refusal, refusals};
use crate::stages::{Plan, Scene, plan, scene_at};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Save {
    /// Every plot one has bought or built on, by the plot's id.
    pub plots: BTreeMap<String, PlotSave>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlotSave {
    pub owned: bool,
    pub build: Build,
    pub job: Option<Job>,
}

/// Work under way: it goes from `from` to `to`, and `minute` work-minutes are done.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Job {
    pub from: Build,
    pub to: Build,
    pub minute: u32,
}

/// Why a job cannot start. Each says what the owner must do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum JobError {
    /// Buy the plot first.
    NotOwned,
    /// Something is already going up or coming down on the plot.
    Busy,
    /// The build breaks a rule; these are the reasons.
    Refused(Vec<Refusal>),
}

impl JobError {
    pub fn text(&self) -> &'static str {
        match self {
            JobError::NotOwned => "Buy the plot first, then we can talk about building.",
            JobError::Busy => "There is work on the plot already. Let the crew finish first.",
            JobError::Refused(_) => "That will not go on this plot. The reasons are on the plan.",
        }
    }
}

impl Save {
    pub fn owned(&self, plot: &Plot) -> bool {
        self.plots.get(plot.id).is_some_and(|p| p.owned)
    }

    /// The build on the plot as it stands. An empty plot is `Build::default()`.
    pub fn build(&self, plot: &Plot) -> Build {
        self.plots.get(plot.id).map(|p| p.build.clone()).unwrap_or_default()
    }

    /// The build the plot is on its way to: the job's target while work is on, else the build that stands.
    pub fn target(&self, plot: &Plot) -> Build {
        self.plots.get(plot.id).and_then(|p| p.job.as_ref()).map(|j| j.to.clone()).unwrap_or_else(|| self.build(plot))
    }

    /// Buys the plot. Returns `false` if it was already bought.
    pub fn buy(&mut self, plot: &Plot) -> bool {
        let entry = self.plots.entry(plot.id.to_string()).or_default();
        if entry.owned {
            return false;
        }
        entry.owned = true;
        true
    }

    /// Starts building `to` on the plot, from what stands there now. Returns the plan, with its steps and money.
    pub fn start(&mut self, plot: &Plot, to: Build) -> Result<Plan, JobError> {
        if !self.owned(plot) {
            return Err(JobError::NotOwned);
        }
        if self.plots.get(plot.id).is_some_and(|p| p.job.is_some()) {
            return Err(JobError::Busy);
        }
        let reasons = refusals(plot, &to);
        if !reasons.is_empty() {
            return Err(JobError::Refused(reasons));
        }
        self.begin(plot, to)
    }

    /// Takes the building down: the owner keeps the plot and gets the refund when the work is done.
    pub fn demolish(&mut self, plot: &Plot) -> Result<Plan, JobError> {
        if !self.owned(plot) {
            return Err(JobError::NotOwned);
        }
        if self.plots.get(plot.id).is_some_and(|p| p.job.is_some()) {
            return Err(JobError::Busy);
        }
        self.begin(plot, Build::default())
    }

    fn begin(&mut self, plot: &Plot, to: Build) -> Result<Plan, JobError> {
        let from = self.build(plot);
        let work = plan(plot, &from, &to);
        if !work.steps.is_empty() {
            self.plots.entry(plot.id.to_string()).or_default().job = Some(Job { from, to, minute: 0 });
        }
        Ok(work)
    }

    /// The plan of the job under way, worked out again from its two builds.
    pub fn plan_of(&self, plot: &Plot) -> Option<Plan> {
        let job = self.plots.get(plot.id)?.job.as_ref()?;
        Some(plan(plot, &job.from, &job.to))
    }

    /// Moves the job on by `minutes` work-minutes. When it reaches its end, the new build stands and the job is gone.
    pub fn work(&mut self, plot: &Plot, minutes: u32) {
        let Some(work) = self.plan_of(plot) else { return };
        let entry = self.plots.entry(plot.id.to_string()).or_default();
        let Some(job) = entry.job.as_mut() else { return };
        job.minute = (job.minute + minutes).min(work.minutes);
        if job.minute >= work.minutes {
            entry.build = job.to.clone();
            entry.job = None;
        }
    }

    /// What one sees on the plot now, if work is under way.
    pub fn scene(&self, plot: &Plot) -> Option<Scene> {
        let minute = self.plots.get(plot.id)?.job.as_ref()?.minute;
        let work = self.plan_of(plot)?;
        Some(scene_at(plot, &work, minute))
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("plain data always serialises")
    }

    pub fn from_json(text: &str) -> Result<Save, serde_json::Error> {
        serde_json::from_str(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plots::PLOTS;
    use crate::shells::{Roof, Shell, refund};

    fn plot(id: &str) -> Plot {
        *PLOTS.iter().find(|p| p.id == id).unwrap()
    }

    fn shed() -> Build {
        Build { shell: Some(Shell::S), roof: Some(Roof::Flat), ..Build::default() }
    }

    #[test]
    fn a_save_with_a_job_under_way_comes_back_the_same() {
        let p = plot("cellar-street");
        let mut save = Save::default();
        assert!(save.buy(&p));
        save.start(&p, shed()).unwrap();
        save.work(&p, 300);
        let text = save.to_json();
        let back = Save::from_json(&text).unwrap();
        assert_eq!(back, save);
        assert_eq!(back.scene(&p), save.scene(&p));
        assert_eq!(back.to_json(), text);
    }

    #[test]
    fn older_or_smaller_saves_still_load() {
        assert_eq!(Save::from_json("{}").unwrap(), Save::default());
        let save = Save::from_json(r#"{"plots":{"fuel-row":{"owned":true}}}"#).unwrap();
        let p = plot("fuel-row");
        assert!(save.owned(&p));
        assert_eq!(save.build(&p), Build::default());
        assert!(save.plots["fuel-row"].job.is_none());
    }

    #[test]
    fn the_text_is_the_same_every_time_and_sorted_by_plot() {
        let mut save = Save::default();
        save.buy(&plot("tide-gardens"));
        save.buy(&plot("cellar-street"));
        let text = save.to_json();
        assert_eq!(text, save.clone().to_json());
        assert!(text.find("cellar-street").unwrap() < text.find("tide-gardens").unwrap());
    }

    #[test]
    fn a_job_that_is_worked_in_pieces_ends_as_one_that_is_worked_at_once() {
        let p = plot("cellar-street");
        let mut once = Save::default();
        once.buy(&p);
        once.start(&p, shed()).unwrap();
        let total = once.plan_of(&p).unwrap().minutes;
        once.work(&p, total);

        let mut pieces = Save::default();
        pieces.buy(&p);
        pieces.start(&p, shed()).unwrap();
        for _ in 0..total {
            pieces.work(&p, 1);
        }
        assert_eq!(pieces, once);
        assert_eq!(once.build(&p), shed());
        assert!(once.plots["cellar-street"].job.is_none());
    }

    #[test]
    fn a_job_needs_an_owner_a_free_plot_and_a_build_that_is_allowed() {
        let p = plot("cellar-street");
        let mut save = Save::default();
        assert_eq!(save.start(&p, shed()), Err(JobError::NotOwned));
        save.buy(&p);
        let too_many = Build { floors: 9, ..shed() };
        assert!(matches!(save.start(&p, too_many), Err(JobError::Refused(r)) if !r.is_empty()));
        save.start(&p, shed()).unwrap();
        assert_eq!(save.start(&p, shed()), Err(JobError::Busy));
    }

    #[test]
    fn demolition_pays_the_refund_and_leaves_the_plot_empty() {
        let p = plot("cellar-street");
        let mut save = Save::default();
        save.buy(&p);
        save.start(&p, shed()).unwrap();
        let total = save.plan_of(&p).unwrap().minutes;
        save.work(&p, total);
        let down = save.demolish(&p).unwrap();
        assert_eq!(down.money, -refund(&shed()));
        save.work(&p, down.minutes);
        assert_eq!(save.build(&p), Build::default());
        assert!(save.owned(&p));
    }
}
