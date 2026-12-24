use std::env;

const BASE_URL: &str = "https://api.infrai.cc";

#[derive(Debug, Clone, PartialEq)]
pub enum ServiceError {
    MissingEnvironment(&'static str),
    InvalidInput(&'static str),
    Transport(String),
    Infrai(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct LearnerDeadline {
    pub course_id: String,
    pub learner_id: String,
    pub due_date: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DeliveryPlan {
    pub course_id: String,
    pub learner_id: String,
    pub experience: String,
    pub due_date: String,
}

pub fn assign_experience(
    flag_value: &str,
    deadline: LearnerDeadline,
) -> Result<DeliveryPlan, ServiceError> {
    if deadline.course_id.is_empty()
        || deadline.learner_id.is_empty()
        || deadline.due_date.is_empty()
    {
        return Err(ServiceError::InvalidInput(
            "course_id, learner_id, and due_date are required",
        ));
    }
    let experience = match flag_value {
        "treatment" => "treatment",
        "control" => "control",
        _ => {
            return Err(ServiceError::InvalidInput(
                "flag value must be control or treatment",
            ))
        }
    };
    Ok(DeliveryPlan {
        course_id: deadline.course_id,
        learner_id: deadline.learner_id,
        experience: experience.to_string(),
        due_date: deadline.due_date,
    })
}

pub struct InfraiClient {
    key: String,
    base_url: String,
}

impl InfraiClient {
    pub fn from_environment() -> Result<Self, ServiceError> {
        let key = env::var("INFRAI_API_KEY")
            .map_err(|_| ServiceError::MissingEnvironment("INFRAI_API_KEY"))?;
        Ok(Self {
            key,
            base_url: BASE_URL.to_string(),
        })
    }

    async fn request(&self, method: &str, path: &str) -> Result<serde_json::Value, ServiceError> {
        let url = format!("{}{}", self.base_url, path);
        let client = reqwest::blocking::Client::new();
        let method = match method {
            "GET" => reqwest::Method::GET,
            _ => return Err(ServiceError::InvalidInput("unsupported HTTP method")),
        };
        let request = client
            .request(method, url)
            .bearer_auth(&self.key)
            .header(reqwest::header::ACCEPT, "application/json");
        let response = request
            .send()
            .map_err(|e| ServiceError::Transport(e.to_string()))?;
        let body = response
            .text()
            .map_err(|e| ServiceError::Transport(e.to_string()))?;
        let envelope: serde_json::Value = serde_json::from_str(&body)
            .map_err(|e| ServiceError::Infrai(format!("invalid response envelope: {e}")))?;
        if envelope.get("ok").and_then(serde_json::Value::as_bool) != Some(true) {
            return Err(ServiceError::Infrai(body));
        }
        envelope
            .get("data")
            .cloned()
            .ok_or_else(|| ServiceError::Infrai(body))
    }

    pub async fn learner(&self, user_id: &str) -> Result<serde_json::Value, ServiceError> {
        self.request("GET", &format!("/v1/auth/user/get/{user_id}"))
            .await
    }

    pub async fn flag_value(&self, key: &str, user_id: &str) -> Result<String, ServiceError> {
        // Infrai capability: flags.get_value
        let data = self
            .request(
                "GET",
                &format!("/v1/flags/get_value/{key}?user_id={user_id}"),
            )
            .await?;
        data.get("value")
            .and_then(serde_json::Value::as_str)
            .or_else(|| data.as_str())
            .map(str::to_owned)
            .ok_or_else(|| ServiceError::Infrai("flag response data has no string value".into()))
    }
}

pub async fn plan_delivery(
    client: &InfraiClient,
    deadline: LearnerDeadline,
    flag_key: &str,
) -> Result<DeliveryPlan, ServiceError> {
    let _user = client.learner(&deadline.learner_id).await?;
    let value = client.flag_value(flag_key, &deadline.learner_id).await?;
    assign_experience(&value, deadline)
}

fn block_on<F: std::future::Future>(future: F) -> F::Output {
    use std::task::{Context, Poll, RawWaker, RawWakerVTable, Waker};
    fn clone(_: *const ()) -> RawWaker {
        raw_waker()
    }
    fn noop(_: *const ()) {}
    fn raw_waker() -> RawWaker {
        RawWaker::new(
            std::ptr::null(),
            &RawWakerVTable::new(clone, noop, noop, noop),
        )
    }
    let waker = unsafe { Waker::from_raw(raw_waker()) };
    let mut context = Context::from_waker(&waker);
    let mut future = std::pin::pin!(future);
    loop {
        if let Poll::Ready(value) = future.as_mut().poll(&mut context) {
            return value;
        }
    }
}

fn main() {
    let client = InfraiClient::from_environment().expect("INFRAI_API_KEY is required");
    let learner_id = env::args()
        .nth(1)
        .expect("usage: deadline_service <learner-id>");
    let deadline = LearnerDeadline {
        course_id: "course-rust-101".into(),
        learner_id,
        due_date: "2026-11-15".into(),
    };
    let flag_key = env::var("INFRAI_FLAG_KEY").expect("INFRAI_FLAG_KEY is required");
    let plan =
        block_on(plan_delivery(&client, deadline, &flag_key)).expect("Infrai request failed");
    println!(
        "{}: {} delivery due {}",
        plan.learner_id, plan.experience, plan.due_date
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn treatment_preserves_deadline_for_the_stable_learner_bucket() {
        let deadline = LearnerDeadline {
            course_id: "course-7".into(),
            learner_id: "learner-7".into(),
            due_date: "2026-12-01".into(),
        };
        let plan = assign_experience("treatment", deadline).unwrap();
        assert_eq!(plan.experience, "treatment");
        assert_eq!(plan.learner_id, "learner-7");
        assert_eq!(plan.due_date, "2026-12-01");
    }
}
