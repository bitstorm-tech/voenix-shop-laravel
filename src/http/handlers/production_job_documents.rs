use laravel::http::Download;
use laravel::inertia;
use laravel::prelude::*;

use crate::models::{ArtifactProblem, ProductionChannel, ProductionJob, User};
use crate::support::production::shipping::Reporter;

/// The job's stored PDF, verified against its digest. A SPOD job has no document and answers like
/// an unknown one; a document that is late, gone, or wrong sends the user back with the reason.
pub async fn show(user: Authenticated<User>, job: ProductionJob) -> laravel::Result<Response> {
    if Reporter::of(&user, &job).is_none() || job.fulfillment_channel != ProductionChannel::Sftp {
        return Err(laravel::abort(404));
    }
    let problem = match job.artifact().await? {
        Ok(bytes) => return Ok(Download::new(job.file_name, bytes).into_response()),
        Err(problem) => problem,
    };
    if problem != ArtifactProblem::NotGenerated {
        tracing::error!(
            job_id = job.id,
            code = problem.code(),
            "A generated production artifact is unavailable"
        );
    }
    inertia::flash(
        "toast",
        match problem {
            ArtifactProblem::NotGenerated => "The production document has not been generated yet. Try again shortly.",
            ArtifactProblem::Missing => {
                "The production document is not available any more. Please report this job to the shop."
            }
            ArtifactProblem::DigestMismatch => {
                "The production document is not available. Please report this job to the shop."
            }
        },
    )?;

    Ok(Redirect::back().into_response())
}
