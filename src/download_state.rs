//! One lifecycle vocabulary shared by native transfers, the UI and suspension guards.
pub fn classify(completed:bool,paused:bool,interrupted:bool,user_cancelled:bool,resumable:bool)->&'static str{
    if completed{"completed"}else if user_cancelled{"cancelled"}else if paused{"paused"}else if interrupted{if resumable{"interrupted"}else{"failed"}}else{"in_progress"}
}
pub fn active(row:&serde_json::Value)->bool{row["state"].as_str()==Some("in_progress")}
#[cfg(test)]mod tests{use super::*;#[test]fn terminal_and_paused_transfers_never_hold_the_global_sleep_guard(){
    for(completed,paused,interrupted,cancelled,resumable,want)in[(true,false,false,false,false,"completed"),(false,true,true,false,true,"paused"),(false,false,true,true,false,"cancelled"),(false,false,true,false,true,"interrupted"),(false,false,true,false,false,"failed"),(false,false,false,false,false,"in_progress")]{let state=classify(completed,paused,interrupted,cancelled,resumable);assert_eq!(state,want);assert_eq!(active(&serde_json::json!({"state":state})),want=="in_progress");}
}}
