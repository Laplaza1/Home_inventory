
use axum_governor::{GovernorLayer, Quota, nz};
use real::RealIpLayer;
use axum::{routing::get, Router};
use axum_governor::{GovernorConfigBuilder, PeerIp};

use tower_http::cors::{CorsLayer, AllowOrigin};
use std::{fmt::format, net::SocketAddr};

use axum::{
    http::{ HeaderValue, Method}, routing::{delete, post, put},
};
use std::{env, sync::Arc};
use dotenv::dotenv;
use tokio_cron_scheduler::{Job, JobScheduler};



mod routes;
use routes::{*};
use log::{*};
mod Auth;
use Auth::{*};


async fn setup_cron(state: Arc<AppState>)-> JobScheduler {

    let sched = JobScheduler::new().await.expect("Failed to create scheduler");

    let job_state = Arc::clone(&state);

    let job = Job::new_async("0 */14 * * * *", move |_uuid,_lock|{

        let state = Arc::clone(&job_state);

        Box::pin(async move {

            println!("Running scheduled task for :{}",<std::option::Option<std::string::String> as Clone>::clone(&state.service).unwrap());
            let test_url = format!("{:?}/test",std::env::var("RENDER_EXTERNAL_URL").ok().unwrap());
            
            match reqwest::Client::new().get( test_url).send().await 
                {
               
                    Ok(res)=>println!("Keep-alive ping: {}",res.status()),
                    Err(err)=>eprintln!("Keep-alive ping failed: {}",err)

                } 
        })
    })
    .expect("Failed to create cron job");

    sched.add(job).await.expect("failed to add job");
    sched


}









#[tokio::main]
async fn main() {
    dotenv().ok();
    match simple_logging::log_to_file(
        match env::var("LOG_FILE")
            {
                Ok(x)=>{println!("Log File found");x},
                Err(error)=>{error!("{error}@ finding log file! ");"app.log".to_string()},

            }, LevelFilter::Info)
                {
                    Ok(_)=>{},
                    Err(error)=>{error!("{error}")}
                };
    info!("Application Starting up ");
    test_jwt_().await;
    
    

    let port = match env::var("PORT").ok()
        {
            Some(x)=>{x},
            _=>{"10000".to_string()}
        };

    println!("Port: {}",port.clone());
    let cfg = GovernorConfigBuilder::default()
        .with_extractor(PeerIp::default())
        .expect_connect_info()
        .quota_default(Quota::requests_per_second(nz!(50u32)))
        .finish()
        .unwrap();


    let origins = vec![
        HeaderValue::from_static("http://localhost:3000"),
        HeaderValue::from_static("http://localhost"),
        HeaderValue::from_static("http://127.0.0.1:5500"),
        HeaderValue::from_static("https://laplaza1.github.io"),
    ];

    let cliento = handle_client().await;
    let state = AppState { client: Arc::new(cliento),service: Option::Some("heartbeat".to_string()) };
    //let allowed_origins:[tower_http::cors::AllowOrigin;2] = ["http://localhost".parse().unwrap(),"http://127.0.0.1:5500".parse().unwrap()];
    let cors = CorsLayer::new()
        .allow_methods([Method::GET, Method::POST,Method::PUT,Method::DELETE]) // Allow GET and POST
        .allow_origin(AllowOrigin::list(origins))
        .allow_headers([axum::http::header::CONTENT_TYPE,axum::http::header::COOKIE])
        .allow_credentials(true);

    let scheduler = setup_cron(Arc::clone(&&Arc::new(state.clone()))).await;
    scheduler.start().await.expect("Failed to start scheduler");


    let app = Router::new()

    //User
    .route("/user", post(create_user)).with_state(state.clone())
    .route("/user/{user_id}", get(check_user)).with_state(state.clone())
    .route("/user",put(change_user)).with_state(state.clone())
    .route("/user/{user_id}",delete(delete_user)).with_state(state.clone())
    .route("/", get(|| async { axum::http::StatusCode::OK }))

    
    .route("/pending",post(create_pending)).with_state(state.clone())



    //login
    .route("/login",post(login)).with_state(state.clone())

    //Item
    .route("/item",post(insert_item)).with_state(state.clone())
    .route("/item",get(get_item)).with_state(state.clone())
    .route("/specificItem/{item_id}",get(specific_item)).with_state(state.clone())
    .route("/item",put(change_item)).with_state(state.clone())
    .route("/item",delete(delete_item)).with_state(state.clone())

    //recipe
    .route("/recipe",post(create_recipe)).with_state(state.clone())
    .route("/recipe",get(get_recipes)).with_state(state.clone())
    // .route("/recipes/{recipeID}", get(specific_recipe))
    // .route("/recipe/{recipeID}",delete(delete_recipe))
    
    .route("/cookies", get(show_cookies))
    .route("/test",get(test)).with_state(state.clone())


    .route("/notify",post(send_notification).with_state(state.clone()))
    //Data paths

    .route("/data",get(pull_data)).with_state(state.clone())
    .route("/graph/{id}",get(pull_specific_data)).with_state(state.clone())
    .route("/admin_data",get(general_data)).with_state(state.clone())



    .layer(cors)
    .layer(tower::ServiceBuilder::new()
            .layer(RealIpLayer::default()) // Extracts the real IP
            .layer(GovernorLayer::new(cfg)));

     let listener = tokio::net::TcpListener::bind(format!("0.0.0.0:{}",port)).await.unwrap();
    axum::serve(listener, app.into_make_service_with_connect_info::<SocketAddr>(),).await.unwrap();
}







