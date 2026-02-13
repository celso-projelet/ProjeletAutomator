use leptos::*;
use leptos_meta::*;

use crate::components::result_display::ResultsDisplay;
use crate::models::AutomateResponse;

#[server(RunAutomation, "/api")]
pub async fn run_automation() -> Result<AutomateResponse, ServerFnError> {
    #[cfg(feature = "ssr")]
    {
        return crate::automation::run_automation_workflow().await;
    }

    #[cfg(not(feature = "ssr"))]
    {
        Err(ServerFnError::ServerError(
            "RunAutomation is only available when the 'ssr' feature is enabled.".to_string(),
        ))
    }
}

#[component]
pub fn App() -> impl IntoView {
    // Provides context for all meta components (Title, Stylesheet, etc.)
    provide_meta_context();

    let (result, set_result) = create_signal::<Option<AutomateResponse>>(None);
    let run_action = create_action(move |_| async move {
        match run_automation().await {
            Ok(response) => set_result.set(Some(response)),
            Err(error) => {
                set_result.set(Some(AutomateResponse {
                    status: "failed".to_string(),
                    ai_summary: "Automation failed before completion.".to_string(),
                    corrections: Vec::new(),
                    helpers: Vec::new(),
                    results: Vec::new(),
                    error: Some(error.to_string()),
                }));
            }
        }
    });

    view! {
        <Stylesheet id="leptos" href="/pkg/playwright_automation.css"/>
        <Title text="Projelet Automator"/>

        <div class="container">
            <h1>"Projelet Automator usando Rust e Leptos"</h1>
            <button
                disabled=move || run_action.pending().get()
                on:click=move |_| run_action.dispatch(())
            >
                "Executar Automação"
            </button>
            {move || run_action.pending().get().then_some(view! { <p>"Rodando automação..."</p> })}
            <ResultsDisplay result=result/>
        </div>
    }
}
